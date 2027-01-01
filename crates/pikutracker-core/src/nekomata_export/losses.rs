use super::effects::Plan;
use super::filtered_instrument::FilteredInstrument;
use super::instruments::stand_in;
use super::played::{PlayedEntry, played_entries};
use super::slices::steps_past_the_slices;
use super::split::Split;
use super::tune_list::ListedTune;
use crate::export::first_in_song_order;
use crate::picotron_export::{BUILT_IN_INSTRUMENTS, LossPlace, filter_names};
use crate::project::{Filters, InstrumentSound, PhraseId, PhraseStep, Project, SongPlace, Tune};
use std::collections::BTreeSet;
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NekomataLoss {
    Filter {
        phrase: PhraseId,
        filter: &'static str,
        first_play: LossPlace,
    },
    CustomInstrument {
        instrument: u8,
        name: Option<String>,
        stand_in: u8,
    },
    CustomInstrumentReverb {
        instrument: u8,
        name: Option<String>,
    },
    PastTheSlices {
        phrase: PhraseId,
        step: usize,
        first_play: LossPlace,
    },
    Arpeggio {
        phrase: PhraseId,
        step: usize,
        first_play: LossPlace,
    },
    LeadInReplayed {
        phrase: PhraseId,
        first_play: LossPlace,
    },
    TuneSuffixed {
        tune: usize,
        first_row: usize,
        name: String,
        key: String,
    },
}

impl fmt::Display for NekomataLoss {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Filter { phrase, filter, .. } => {
                write!(formatter, "PHRASE {:02X} LOSES {filter}", phrase.number())
            }
            Self::Arpeggio { phrase, step, .. } => write!(
                formatter,
                "PHRASE {:02X} STEP {step:02X} LOSES ITS ARPEGGIO",
                phrase.number()
            ),
            Self::PastTheSlices { phrase, step, .. } => write!(
                formatter,
                "PHRASE {:02X} STEP {step:02X} IS SILENT, TRANSPOSED TOO FAR",
                phrase.number()
            ),
            Self::LeadInReplayed { phrase, .. } => write!(
                formatter,
                "PHRASE {:02X} REPLAYS ITS LEAD-IN",
                phrase.number()
            ),
            Self::CustomInstrument {
                instrument,
                name,
                stand_in,
            } => {
                write_custom_instrument(formatter, *instrument, name.as_deref())?;
                write!(
                    formatter,
                    "IS A {} STAND-IN",
                    BUILT_IN_INSTRUMENTS[usize::from(*stand_in)]
                        .name
                        .to_uppercase()
                )
            }
            Self::CustomInstrumentReverb { instrument, name } => {
                write_custom_instrument(formatter, *instrument, name.as_deref())?;
                formatter.write_str("LOSES REVERB")
            }
            Self::TuneSuffixed {
                tune, name, key, ..
            } => write!(
                formatter,
                "TUNE {tune} IS LISTED AS {}, {} IS TAKEN",
                key.to_uppercase(),
                name.to_uppercase()
            ),
        }
    }
}

fn write_custom_instrument(
    formatter: &mut fmt::Formatter<'_>,
    instrument: u8,
    name: Option<&str>,
) -> fmt::Result {
    write!(formatter, "INSTRUMENT {instrument:X} ")?;
    name.map_or(Ok(()), |name| write!(formatter, "{name} "))
}

fn first_plays(project: &Project, tunes: &[Tune]) -> Vec<PlayedEntry> {
    first_in_song_order(
        played_entries(project, tunes),
        |played| played.place,
        |played| played.phrase,
    )
}

fn lost_filters(phrase_filters: Filters) -> Filters {
    let mut lost = Filters::default();
    lost.set_noiz(phrase_filters.noiz());
    lost.set_reverb(phrase_filters.reverb().into());
    lost
}

fn phrase_losses(
    project: &Project,
    phrase: PhraseId,
    at_step: impl Fn(usize) -> LossPlace,
) -> Vec<NekomataLoss> {
    let filters = filter_names(lost_filters(project.phrase(phrase).filters()))
        .into_iter()
        .map(|filter| NekomataLoss::Filter {
            phrase,
            filter,
            first_play: at_step(0),
        });
    let played = project.phrase(phrase);
    let arpeggios = Plan::of(project, played, Split::of(project, played))
        .lost_arpeggios
        .into_iter()
        .map(|step| NekomataLoss::Arpeggio {
            phrase,
            step,
            first_play: at_step(step),
        });
    filters.chain(arpeggios).collect()
}

fn notes_past_the_slices(project: &Project, tunes: &[Tune]) -> impl Iterator<Item = NekomataLoss> {
    let silent_steps = played_entries(project, tunes).flat_map(|played| {
        steps_past_the_slices(
            project,
            project.phrase(played.phrase),
            played.transpose,
            played.row_ticks,
        )
        .into_iter()
        .map(move |step_index| {
            let place = SongPlace {
                step_index,
                ..played.place
            };
            (played.phrase, place)
        })
    });
    first_in_song_order(
        silent_steps,
        |&(_, place)| place,
        |&(phrase, place)| (phrase, place.step_index),
    )
    .into_iter()
    .map(|(phrase, place)| NekomataLoss::PastTheSlices {
        phrase,
        step: place.step_index,
        first_play: LossPlace::Song(place),
    })
}

pub(super) fn song_losses(project: &Project, tunes: &[Tune]) -> Vec<NekomataLoss> {
    first_plays(project, tunes)
        .into_iter()
        .flat_map(|played| {
            phrase_losses(project, played.phrase, |step_index| {
                LossPlace::Song(SongPlace {
                    step_index,
                    ..played.place
                })
            })
        })
        .chain(notes_past_the_slices(project, tunes))
        .collect()
}

pub(super) fn loose_phrase_losses(project: &Project, phrase: PhraseId) -> Vec<NekomataLoss> {
    let mut losses = phrase_losses(project, phrase, |step_index| {
        LossPlace::LoosePhrase(PhraseStep { phrase, step_index })
    });
    let has_a_lead_in = project
        .phrase(phrase)
        .phrase_loop()
        .is_some_and(|repeats| repeats.start > 0);
    if has_a_lead_in {
        losses.push(NekomataLoss::LeadInReplayed {
            phrase,
            first_play: LossPlace::LoosePhrase(PhraseStep::first(phrase)),
        });
    }
    losses
}

pub(super) fn custom_instrument_losses(
    project: &Project,
    played: &BTreeSet<FilteredInstrument>,
) -> Vec<NekomataLoss> {
    let instruments: BTreeSet<u8> = played.iter().map(|played| played.instrument()).collect();
    instruments
        .into_iter()
        .filter_map(|instrument| Some((instrument, project.custom_instrument(instrument)?)))
        .flat_map(|(instrument, custom)| {
            let (stand_in, reverb) = match &custom.sound {
                InstrumentSound::Sfx(sfx) => (None, sfx.filters.reverb()),
                InstrumentSound::Waveform(wave) => {
                    (Some(stand_in(project, instrument)), wave.reverb)
                }
            };
            let stand_in = stand_in.map(|stand_in| NekomataLoss::CustomInstrument {
                instrument,
                name: custom.name.clone(),
                stand_in,
            });
            let reverb = (reverb > 0).then(|| NekomataLoss::CustomInstrumentReverb {
                instrument,
                name: custom.name.clone(),
            });
            stand_in.into_iter().chain(reverb)
        })
        .collect()
}

pub(super) fn tune_list_losses(listed: &[ListedTune]) -> Vec<NekomataLoss> {
    listed
        .iter()
        .filter(|listed| listed.is_suffixed())
        .map(|listed| NekomataLoss::TuneSuffixed {
            tune: listed.tune.number(),
            first_row: listed.tune.first_row(),
            name: listed.name.clone(),
            key: listed.key.clone(),
        })
        .collect()
}
