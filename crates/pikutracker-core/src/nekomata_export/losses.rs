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
}

impl NekomataLoss {
    pub const fn place(&self) -> LossPlace {
        match self {
            Self::Filter { first_play, .. } => *first_play,
        }
    }
}

impl fmt::Display for NekomataLoss {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Filter { phrase, filter, .. } => {
                write!(formatter, "PHRASE {:02X} LOSES {filter}", phrase.number())
            }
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
