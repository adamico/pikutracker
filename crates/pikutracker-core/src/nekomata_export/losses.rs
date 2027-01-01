use super::effects::Plan;
use super::filtered_instrument::FilteredInstrument;
use super::played::{PlayedEntry, played_entries};
use super::slices::steps_past_the_slices;
use super::slides::steps_losing_a_slide;
use super::split::Split;
use super::tune_list::ListedTune;
use crate::export::first_in_song_order;
use crate::picotron_export::{LossPlace, filter_names};
use crate::project::{Filters, InstrumentSound, PhraseId, PhraseStep, Project, SongPlace, Tune};
use std::collections::{BTreeSet, HashMap};
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NekomataLoss {
    Filter {
        phrase: PhraseId,
        filter: &'static str,
        first_play: LossPlace,
    },
    CustomInstrumentReverb {
        instrument: u8,
        name: Option<String>,
    },
    OutOfTime {
        phrase: PhraseId,
        step: usize,
        first_play: LossPlace,
    },
    PastTheSlices {
        phrase: PhraseId,
        step: usize,
        first_play: LossPlace,
    },
    Slide {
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

fn write_custom_instrument(
    formatter: &mut fmt::Formatter<'_>,
    instrument: u8,
    name: Option<&str>,
) -> fmt::Result {
    write!(formatter, "INSTRUMENT {instrument:X} ")?;
    name.map_or(Ok(()), |name| write!(formatter, "{name} "))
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
            Self::Slide { phrase, step, .. } => write!(
                formatter,
                "PHRASE {:02X} STEP {step:02X} LOSES ITS SLIDE",
                phrase.number()
            ),
            Self::OutOfTime { phrase, step, .. } => write!(
                formatter,
                "PHRASE {:02X} STEP {step:02X} PLAYS ITS INSTRUMENT OUT OF TIME",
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

fn first_plays_of_steps(
    project: &Project,
    tunes: &[Tune],
    steps_losing: impl Fn(PlayedEntry) -> Vec<usize>,
    loss: impl Fn(PhraseId, usize, LossPlace) -> NekomataLoss,
) -> Vec<NekomataLoss> {
    let steps = played_entries(project, tunes).flat_map(|played| {
        steps_losing(played).into_iter().map(move |step_index| {
            let place = SongPlace {
                step_index,
                ..played.place
            };
            (played.phrase, place)
        })
    });
    first_in_song_order(
        steps,
        |&(_, place)| place,
        |&(phrase, place)| (phrase, place.step_index),
    )
    .into_iter()
    .map(|(phrase, place)| loss(phrase, place.step_index, LossPlace::Song(place)))
    .collect()
}

const fn lost_slide(phrase: PhraseId, step: usize, first_play: LossPlace) -> NekomataLoss {
    NekomataLoss::Slide {
        phrase,
        step,
        first_play,
    }
}

const fn out_of_time(phrase: PhraseId, step: usize, first_play: LossPlace) -> NekomataLoss {
    NekomataLoss::OutOfTime {
        phrase,
        step,
        first_play,
    }
}

const fn past_the_slices(phrase: PhraseId, step: usize, first_play: LossPlace) -> NekomataLoss {
    NekomataLoss::PastTheSlices {
        phrase,
        step,
        first_play,
    }
}

pub(super) type StepsOutOfTime = HashMap<PhraseId, BTreeSet<usize>>;

fn steps_of(steps_out_of_time: &StepsOutOfTime, phrase: PhraseId) -> Vec<usize> {
    steps_out_of_time
        .get(&phrase)
        .into_iter()
        .flatten()
        .copied()
        .collect()
}

pub(super) fn song_losses(
    project: &Project,
    tunes: &[Tune],
    steps_out_of_time: &StepsOutOfTime,
) -> Vec<NekomataLoss> {
    let losing_slides = |played: PlayedEntry| {
        let phrase = project.phrase(played.phrase);
        steps_losing_a_slide(project, phrase, played.transpose, played.row_ticks)
    };
    let losing_time = |played: PlayedEntry| {
        let ticks_per_step = u32::from(project.phrase(played.phrase).speed());
        let mut steps = steps_of(steps_out_of_time, played.phrase);
        steps.retain(|&step| step as u32 * ticks_per_step < played.row_ticks);
        steps
    };
    let silent = |played: PlayedEntry| {
        let phrase = project.phrase(played.phrase);
        steps_past_the_slices(project, phrase, played.transpose, played.row_ticks)
    };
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
        .chain(first_plays_of_steps(
            project,
            tunes,
            losing_slides,
            lost_slide,
        ))
        .chain(first_plays_of_steps(
            project,
            tunes,
            losing_time,
            out_of_time,
        ))
        .chain(first_plays_of_steps(
            project,
            tunes,
            silent,
            past_the_slices,
        ))
        .collect()
}

pub(super) fn loose_phrase_losses(
    project: &Project,
    phrase: PhraseId,
    steps_out_of_time: &StepsOutOfTime,
) -> Vec<NekomataLoss> {
    let at_step = |step_index| LossPlace::LoosePhrase(PhraseStep { phrase, step_index });
    let played = project.phrase(phrase);
    let mut losses = phrase_losses(project, phrase, at_step);
    losses.extend(
        steps_losing_a_slide(project, played, 0, played.ticks())
            .into_iter()
            .map(|step| lost_slide(phrase, step, at_step(step))),
    );
    losses.extend(
        steps_of(steps_out_of_time, phrase)
            .into_iter()
            .map(|step| out_of_time(phrase, step, at_step(step))),
    );
    let has_a_lead_in = played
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
        .filter(|(_, custom)| match &custom.sound {
            InstrumentSound::Sfx(sfx) => sfx.filters.reverb() > 0,
            InstrumentSound::Waveform(wave) => wave.reverb > 0,
        })
        .map(
            |(instrument, custom)| NekomataLoss::CustomInstrumentReverb {
                instrument,
                name: custom.name.clone(),
            },
        )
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
