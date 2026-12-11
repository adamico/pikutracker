use crate::cart::Sfx;
use crate::export::{CompiledSong, SfxOrigin};
use crate::project::{PhraseId, SongPlace, Track};
use std::fmt;

const UNHEARD_TRACK: Track = Track::from_index(3);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum C64Loss {
    UnheardTrack {
        phrase: PhraseId,
        first_play: SongPlace,
    },
}

impl C64Loss {
    pub const fn place(&self) -> SongPlace {
        match self {
            Self::UnheardTrack { first_play, .. } => *first_play,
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
        }
    }
}

pub(super) fn losses(songs: &[CompiledSong]) -> Vec<C64Loss> {
    let mut origins: Vec<&SfxOrigin> = songs
        .iter()
        .flat_map(|song| &song.sfx)
        .filter(|sfx| holds_notes(Sfx::new(&sfx.bytes)))
        .flat_map(|sfx| &sfx.origins)
        .filter(|origin| origin.track == UNHEARD_TRACK.index())
        .collect();
    origins.sort_by_key(|origin| origin.place(0).song_order());
    let mut losses: Vec<C64Loss> = Vec::new();
    for origin in origins {
        let listed = losses.iter().any(|loss| match loss {
            C64Loss::UnheardTrack { phrase, .. } => *phrase == origin.phrase,
        });
        if !listed {
            losses.push(C64Loss::UnheardTrack {
                phrase: origin.phrase,
                first_play: origin.place(0),
            });
        }
    }
    losses
}

fn holds_notes(sfx: Sfx) -> bool {
    (0..sfx.played_length()).any(|index| sfx.note(index).volume > 0)
}
