use super::tune_list::ListedTune;
use crate::picotron_export::{LossPlace, filter_names};
use crate::project::{ChainRowPlace, PhraseId, Project, SongPlace, TRACKS, Tune};
use std::collections::BTreeSet;
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NekomataLoss {
    Filter {
        phrase: PhraseId,
        filter: &'static str,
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

fn first_plays(project: &Project, tunes: &[Tune]) -> Vec<(PhraseId, SongPlace)> {
    let mut seen = BTreeSet::new();
    let mut plays = Vec::new();
    for song_row in tunes.iter().copied().flat_map(Tune::rows) {
        for entry in project.played_chain_rows(song_row) {
            for track in 0..TRACKS {
                let Some(chain_entry) = project.chain_row_entry(song_row, track, entry) else {
                    continue;
                };
                let phrase = chain_entry.phrase();
                if seen.insert(phrase.number()) {
                    let chain_row = ChainRowPlace { song_row, entry };
                    plays.push((
                        phrase,
                        SongPlace {
                            chain_row,
                            track,
                            step_index: 0,
                        },
                    ));
                }
            }
        }
    }
    plays
}

pub(super) fn song_losses(project: &Project, tunes: &[Tune]) -> Vec<NekomataLoss> {
    first_plays(project, tunes)
        .into_iter()
        .flat_map(|(phrase, place)| {
            filter_names(project.phrase(phrase).filters())
                .into_iter()
                .map(move |filter| NekomataLoss::Filter {
                    phrase,
                    filter,
                    first_play: LossPlace::Song(place),
                })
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
