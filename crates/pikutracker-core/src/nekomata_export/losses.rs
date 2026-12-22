use super::effects::{arpeggio_lost_on_repeats, lost_arpeggios};
use super::instruments::{is_custom, stand_in};
use super::played::{PlayedEntry, played_entries};
use super::tune_list::ListedTune;
use crate::export::first_in_song_order;
use crate::picotron_export::{BUILT_IN_INSTRUMENTS, LossPlace, filter_names};
use crate::project::{PhraseId, PhraseStep, Project, SongPlace, Tune};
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
    Arpeggio {
        phrase: PhraseId,
        step: usize,
        first_play: LossPlace,
    },
    ArpeggioOnRepeats {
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
            Self::ArpeggioOnRepeats { phrase, step, .. } => write!(
                formatter,
                "PHRASE {:02X} STEP {step:02X} LOSES ITS ARPEGGIO ON REPEATS",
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
                write!(formatter, "INSTRUMENT {instrument:X} ")?;
                if let Some(name) = name {
                    write!(formatter, "{name} ")?;
                }
                write!(
                    formatter,
                    "IS A {} STAND-IN",
                    BUILT_IN_INSTRUMENTS[usize::from(*stand_in)]
                        .name
                        .to_uppercase()
                )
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

fn phrase_losses(
    project: &Project,
    phrase: PhraseId,
    at_step: impl Fn(usize) -> LossPlace,
) -> Vec<NekomataLoss> {
    let filters = filter_names(project.phrase(phrase).filters())
        .into_iter()
        .map(|filter| NekomataLoss::Filter {
            phrase,
            filter,
            first_play: at_step(0),
        });
    let arpeggios = lost_arpeggios(project.phrase(phrase))
        .into_iter()
        .map(|step| NekomataLoss::Arpeggio {
            phrase,
            step,
            first_play: at_step(step),
        });
    let repeats = arpeggio_lost_on_repeats(project.phrase(phrase)).map(|step| {
        NekomataLoss::ArpeggioOnRepeats {
            phrase,
            step,
            first_play: at_step(step),
        }
    });
    filters.chain(arpeggios).chain(repeats).collect()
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

pub(super) fn stand_in_losses(project: &Project, instruments: &BTreeSet<u8>) -> Vec<NekomataLoss> {
    instruments
        .iter()
        .copied()
        .filter(|&instrument| is_custom(instrument))
        .map(|instrument| NekomataLoss::CustomInstrument {
            instrument,
            name: project
                .custom_instrument_name(instrument)
                .map(str::to_owned),
            stand_in: stand_in(project, instrument),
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
