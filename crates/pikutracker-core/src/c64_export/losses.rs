use super::timing::FASTEST_TEMPO;
use crate::cart::Sfx;
use crate::export::{CompiledSong, SfxOrigin};
use crate::project::{PhraseId, SongPlace, Track};
use std::fmt;
use std::mem::discriminant;

const UNHEARD_TRACK: Track = Track::from_index(3);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum C64Loss {
    UnheardTrack {
        phrase: PhraseId,
        first_play: SongPlace,
    },
    TooFast {
        phrase: PhraseId,
        speed: u8,
        first_play: SongPlace,
    },
    FoldedVolume {
        instrument: u8,
        volume: u8,
        played_at: u8,
        first_note: SongPlace,
    },
}

impl C64Loss {
    pub const fn place(&self) -> SongPlace {
        match self {
            Self::UnheardTrack { first_play, .. } | Self::TooFast { first_play, .. } => *first_play,
            Self::FoldedVolume { first_note, .. } => *first_note,
        }
    }

    const fn phrase(&self) -> Option<PhraseId> {
        match self {
            Self::UnheardTrack { phrase, .. } | Self::TooFast { phrase, .. } => Some(*phrase),
            Self::FoldedVolume { .. } => None,
        }
    }
}

impl fmt::Display for C64Loss {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnheardTrack { phrase, .. } => write!(
                formatter,
                "PHRASE {:02X} ON T{} IS NOT HEARD",
                phrase.number(),
                UNHEARD_TRACK.number()
            ),
            Self::TooFast { phrase, speed, .. } => write!(
                formatter,
                "PHRASE {:02X} AT SPEED {speed} PLAYS AT SPEED {FASTEST_TEMPO}",
                phrase.number()
            ),
            Self::FoldedVolume {
                instrument,
                volume,
                played_at,
                ..
            } => write!(
                formatter,
                "INSTRUMENT {instrument:X} AT VOLUME {volume} PLAYS AT VOLUME {played_at}"
            ),
        }
    }
}

pub(super) fn losses(songs: &[CompiledSong], folds: Vec<C64Loss>) -> Vec<C64Loss> {
    let mut played: Vec<(Sfx, &SfxOrigin)> = songs
        .iter()
        .flat_map(|song| &song.sfx)
        .map(|compiled| (Sfx::new(&compiled.bytes), compiled))
        .filter(|(sfx, _)| holds_notes(*sfx))
        .flat_map(|(sfx, compiled)| compiled.origins.iter().map(move |origin| (sfx, origin)))
        .collect();
    played.sort_by_key(|(_, origin)| origin.place(0).song_order());
    let mut losses: Vec<C64Loss> = Vec::new();
    for (sfx, origin) in played {
        let Some(loss) = phrase_loss(sfx, origin) else {
            continue;
        };
        let listed = losses.iter().any(|known| {
            known.phrase() == loss.phrase() && discriminant(known) == discriminant(&loss)
        });
        if !listed {
            losses.push(loss);
        }
    }
    losses.extend(folds);
    losses
}

fn phrase_loss(sfx: Sfx, origin: &SfxOrigin) -> Option<C64Loss> {
    let (phrase, first_play) = (origin.phrase, origin.place(0));
    if origin.track == UNHEARD_TRACK.index() {
        Some(C64Loss::UnheardTrack { phrase, first_play })
    } else if sfx.speed() < FASTEST_TEMPO {
        Some(C64Loss::TooFast {
            phrase,
            speed: sfx.speed(),
            first_play,
        })
    } else {
        None
    }
}

fn holds_notes(sfx: Sfx) -> bool {
    (0..sfx.played_length()).any(|index| sfx.note(index).volume > 0)
}
