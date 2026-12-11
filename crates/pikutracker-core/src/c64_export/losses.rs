use super::timing::{FASTEST_KEPT_SPEED, FASTEST_TEMPO};
use crate::cart::Sfx;
use crate::export::{CompiledSong, SfxOrigin, first_in_song_order, first_plays};
use crate::picotron_export::{BUILT_IN_INSTRUMENTS, LostPart, filter_names};
use crate::project::{EFFECT_NAMES, PhraseId, Project, SongPlace, Track};
use crate::synth::INST_TRIANGLE;
use std::fmt;
use std::mem::discriminant;

const UNHEARD_TRACK: Track = Track::from_index(3);

#[derive(Clone, Copy, Debug)]
pub(super) struct LostEffect {
    pub(super) phrase: PhraseId,
    pub(super) effect: u8,
    pub(super) place: SongPlace,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct HeldVolume {
    pub(super) phrase: PhraseId,
    pub(super) place: SongPlace,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CustomInstrumentLoss {
    Placeholder,
    Parts(Vec<InstrumentPart>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstrumentPart {
    Lost(LostPart),
    PlayedAs { instrument: u8, played_as: u8 },
    Volumes,
    PulseWidths,
}

impl fmt::Display for InstrumentPart {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Lost(part) => write!(formatter, "{part}"),
            Self::PlayedAs {
                instrument,
                played_as,
            } => write!(
                formatter,
                "{} AS {}",
                built_in_name(*instrument),
                built_in_name(*played_as)
            ),
            Self::Volumes => formatter.write_str("VOLUMES"),
            Self::PulseWidths => formatter.write_str("PULSE WIDTHS"),
        }
    }
}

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
    Filters {
        phrase: PhraseId,
        filters: Vec<&'static str>,
        first_play: SongPlace,
    },
    Effects {
        phrase: PhraseId,
        effects: Vec<&'static str>,
        first_step: SongPlace,
    },
    HeldVolumes {
        phrase: PhraseId,
        first_step: SongPlace,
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
    CustomInstrument {
        instrument: u8,
        name: Option<String>,
        lost: CustomInstrumentLoss,
        first_note: SongPlace,
    },
}

impl C64Loss {
    pub const fn place(&self) -> SongPlace {
        match self {
            Self::UnheardTrack { first_play, .. }
            | Self::TooFast { first_play, .. }
            | Self::Filters { first_play, .. } => *first_play,
            Self::Effects { first_step, .. } | Self::HeldVolumes { first_step, .. } => *first_step,
            Self::SubstitutedInstrument { first_note, .. }
            | Self::FoldedVolume { first_note, .. }
            | Self::CustomInstrument { first_note, .. } => *first_note,
        }
    }

    const fn phrase(&self) -> Option<PhraseId> {
        match self {
            Self::UnheardTrack { phrase, .. }
            | Self::TooFast { phrase, .. }
            | Self::Filters { phrase, .. }
            | Self::Effects { phrase, .. }
            | Self::HeldVolumes { phrase, .. } => Some(*phrase),
            Self::SubstitutedInstrument { .. }
            | Self::FoldedVolume { .. }
            | Self::CustomInstrument { .. } => None,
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
                "PHRASE {:02X} AT SPEED {speed} PLAYS ONE STEP EVERY {FASTEST_TEMPO} TICKS",
                phrase.number()
            ),
            Self::Filters {
                phrase, filters, ..
            } => write!(
                formatter,
                "PHRASE {:02X} LOSES {}",
                phrase.number(),
                filters.join(", ")
            ),
            Self::Effects {
                phrase, effects, ..
            } => write!(
                formatter,
                "PHRASE {:02X} LOSES {}",
                phrase.number(),
                effects.join(", ")
            ),
            Self::HeldVolumes { phrase, .. } => write!(
                formatter,
                "PHRASE {:02X} LOSES VOLUME CHANGES ON HELD NOTES",
                phrase.number()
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
            Self::CustomInstrument {
                instrument,
                name,
                lost,
                ..
            } => {
                write!(formatter, "INSTRUMENT {instrument:X} ")?;
                if let Some(name) = name {
                    write!(formatter, "{name} ")?;
                }
                match lost {
                    CustomInstrumentLoss::Placeholder => write!(
                        formatter,
                        "IS A {} PLACEHOLDER",
                        built_in_name(INST_TRIANGLE)
                    ),
                    CustomInstrumentLoss::Parts(parts) => {
                        let names: Vec<String> =
                            parts.iter().map(InstrumentPart::to_string).collect();
                        write!(formatter, "LOSES {}", names.join(", "))
                    }
                }
            }
        }
    }
}

fn built_in_name(instrument: u8) -> String {
    BUILT_IN_INSTRUMENTS[usize::from(instrument)]
        .name
        .to_uppercase()
}

pub(super) fn losses(
    project: &Project,
    songs: &[CompiledSong],
    lost_effects: &[LostEffect],
    held_volumes: &[HeldVolume],
    instrument_losses: Vec<C64Loss>,
) -> Vec<C64Loss> {
    let phrase_losses = songs
        .iter()
        .flat_map(|song| &song.sfx)
        .map(|compiled| (Sfx::new(&compiled.bytes), compiled))
        .filter(|(sfx, _)| holds_notes(*sfx))
        .flat_map(|(sfx, compiled)| {
            compiled
                .origins
                .iter()
                .filter_map(move |origin| phrase_loss(sfx, origin))
        });
    let mut losses = first_in_song_order(phrase_losses, C64Loss::place, |loss| {
        (loss.phrase(), discriminant(loss))
    });
    losses.extend(filter_losses(project, songs));
    losses.extend(effect_losses(lost_effects));
    losses.extend(
        first_in_song_order(held_volumes, |held| held.place, |held| held.phrase)
            .into_iter()
            .map(|held| C64Loss::HeldVolumes {
                phrase: held.phrase,
                first_step: held.place,
            }),
    );
    losses.extend(instrument_losses);
    losses
}

fn effect_losses(lost_effects: &[LostEffect]) -> Vec<C64Loss> {
    let mut lost = lost_effects.to_vec();
    lost.sort_by_key(|lost| lost.place.song_order());
    let mut losses: Vec<C64Loss> = Vec::new();
    for lost in lost {
        let name = EFFECT_NAMES[usize::from(lost.effect)];
        let listed = losses.iter_mut().find_map(|loss| match loss {
            C64Loss::Effects {
                phrase, effects, ..
            } if *phrase == lost.phrase => Some(effects),
            _ => None,
        });
        match listed {
            Some(effects) => {
                if !effects.contains(&name) {
                    effects.push(name);
                    effects.sort_by_key(|effect| {
                        EFFECT_NAMES.iter().position(|known| known == effect)
                    });
                }
            }
            None => losses.push(C64Loss::Effects {
                phrase: lost.phrase,
                effects: vec![name],
                first_step: lost.place,
            }),
        }
    }
    losses
}

fn filter_losses(project: &Project, songs: &[CompiledSong]) -> Vec<C64Loss> {
    let heard = songs
        .iter()
        .flat_map(|song| &song.sfx)
        .flat_map(|sfx| &sfx.origins)
        .filter(|origin| origin.track != UNHEARD_TRACK.index());
    first_plays(heard)
        .into_iter()
        .filter_map(|origin| {
            let filters = filter_names(project.phrase(origin.phrase).filters());
            (!filters.is_empty()).then(|| C64Loss::Filters {
                phrase: origin.phrase,
                filters,
                first_play: origin.place(0),
            })
        })
        .collect()
}

fn phrase_loss(sfx: Sfx, origin: &SfxOrigin) -> Option<C64Loss> {
    let (phrase, first_play) = (origin.phrase, origin.place(0));
    if origin.track == UNHEARD_TRACK.index() {
        Some(C64Loss::UnheardTrack { phrase, first_play })
    } else if sfx.speed() < FASTEST_KEPT_SPEED {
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
