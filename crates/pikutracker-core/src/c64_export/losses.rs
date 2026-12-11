use crate::cart::Sfx;
use crate::export::{CompiledSong, SfxOrigin};
use crate::picotron_export::BUILT_IN_INSTRUMENTS;
use crate::project::{PhraseId, SongPlace, Track};
use std::fmt;

const UNHEARD_TRACK: Track = Track::from_index(3);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum C64Loss {
    UnheardTrack {
        phrase: PhraseId,
        first_play: SongPlace,
    },
    SubstitutedInstrument {
        instrument: u8,
        played_as: u8,
        first_note: SongPlace,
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
            Self::UnheardTrack { first_play, .. } => *first_play,
            Self::SubstitutedInstrument { first_note, .. }
            | Self::FoldedVolume { first_note, .. } => *first_note,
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
            Self::SubstitutedInstrument {
                instrument,
                played_as,
                ..
            } => write!(
                formatter,
                "INSTRUMENT {instrument:X} {} PLAYS AS {}",
                built_in_name(*instrument),
                built_in_name(*played_as)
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

fn built_in_name(instrument: u8) -> String {
    BUILT_IN_INSTRUMENTS[usize::from(instrument)]
        .name
        .to_uppercase()
}

pub(super) fn losses(song: &CompiledSong, instrument_losses: Vec<C64Loss>) -> Vec<C64Loss> {
    let mut origins: Vec<&SfxOrigin> = song
        .sfx
        .iter()
        .filter(|sfx| holds_notes(Sfx::new(&sfx.bytes)))
        .flat_map(|sfx| &sfx.origins)
        .filter(|origin| origin.track == UNHEARD_TRACK.index())
        .collect();
    origins.sort_by_key(|origin| origin.place(0).song_order());
    let mut losses: Vec<C64Loss> = Vec::new();
    for origin in origins {
        let listed = losses.iter().any(|loss| match loss {
            C64Loss::UnheardTrack { phrase, .. } => *phrase == origin.phrase,
            C64Loss::SubstitutedInstrument { .. } | C64Loss::FoldedVolume { .. } => false,
        });
        if !listed {
            losses.push(C64Loss::UnheardTrack {
                phrase: origin.phrase,
                first_play: origin.place(0),
            });
        }
    }
    losses.extend(instrument_losses);
    losses
}

fn holds_notes(sfx: Sfx) -> bool {
    (0..sfx.played_length()).any(|index| sfx.note(index).volume > 0)
}
