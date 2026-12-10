use super::instruments::{BuiltInInstrument, TRIANGLE_INSTRUMENT, built_in_instrument};
use super::sfx_instrument::{RebuiltSfxInstrument, rebuilt_sfx_instrument};
use super::translate::restart_copy_of;
use crate::cart::Sfx;
use crate::export::{CompiledSong, SfxOrigin};
use crate::picotron_cart::{MusicImage, PicotronEnvelope};
use crate::project::{Filters, PhraseId, Project, SongPlace, custom_instrument_of_slot};
use std::fmt;

const PLACEHOLDER: BuiltInInstrument = TRIANGLE_INSTRUMENT;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InstrumentLoss {
    Placeholder,
    Parts(Vec<LostPart>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LostPart {
    Slide,
    Vibrato,
    Drop,
    FadeIn,
    FadeOut,
    ArpFast,
    ArpSlow,
    Filter(&'static str),
    Speed,
    NotesPastEnvelope,
}

impl fmt::Display for LostPart {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Slide => formatter.write_str("SLIDE"),
            Self::Vibrato => formatter.write_str("VIBRATO"),
            Self::Drop => formatter.write_str("DROP"),
            Self::FadeIn => formatter.write_str("FADE IN"),
            Self::FadeOut => formatter.write_str("FADE OUT"),
            Self::ArpFast => formatter.write_str("ARP FAST"),
            Self::ArpSlow => formatter.write_str("ARP SLOW"),
            Self::Filter(name) => formatter.write_str(name),
            Self::Speed => formatter.write_str("SPEED"),
            Self::NotesPastEnvelope => {
                write!(formatter, "NOTES PAST {}", PicotronEnvelope::VALUES)
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PicotronLoss {
    CustomInstrument {
        instrument: u8,
        name: Option<String>,
        lost: InstrumentLoss,
        first_note: SongPlace,
    },
    Filters {
        phrase: PhraseId,
        filters: Vec<&'static str>,
        first_play: SongPlace,
    },
}

impl PicotronLoss {
    pub const fn place(&self) -> SongPlace {
        match self {
            Self::CustomInstrument { first_note, .. } => *first_note,
            Self::Filters { first_play, .. } => *first_play,
        }
    }

    const fn listing_order(&self) -> (u8, u8) {
        match self {
            Self::CustomInstrument { instrument, .. } => (0, *instrument),
            Self::Filters { .. } => (1, 0),
        }
    }

    fn is_listed_in(&self, losses: &[Self]) -> bool {
        losses.iter().any(|listed| match (self, listed) {
            (
                Self::CustomInstrument { instrument, .. },
                Self::CustomInstrument {
                    instrument: listed, ..
                },
            ) => instrument == listed,
            (Self::Filters { phrase, .. }, Self::Filters { phrase: listed, .. }) => {
                phrase == listed
            }
            _ => false,
        })
    }
}

impl fmt::Display for PicotronLoss {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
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
                    InstrumentLoss::Placeholder => write!(
                        formatter,
                        "IS A {} PLACEHOLDER",
                        PLACEHOLDER.name.to_uppercase()
                    ),
                    InstrumentLoss::Parts(parts) => {
                        let names: Vec<String> = parts.iter().map(LostPart::to_string).collect();
                        write!(formatter, "LOSES {}", names.join(", "))
                    }
                }
            }
            Self::Filters {
                phrase, filters, ..
            } => write!(
                formatter,
                "PHRASE {:02X} LOSES {}",
                phrase.number(),
                filters.join(", ")
            ),
        }
    }
}

pub(super) fn place_custom_instruments(
    image: &mut MusicImage,
    song: &CompiledSong,
    project: &Project,
) {
    for (&slot, sfx) in &song.instruments {
        let instrument = custom_instrument_of_slot(slot);
        let mut written = rebuilt_sfx_instrument(Sfx::new(sfx)).map_or_else(
            || built_in_instrument(&PLACEHOLDER),
            |rebuilt| rebuilt.instrument,
        );
        written.set_name(custom_instrument_name(project, instrument).unwrap_or_default());
        image.set_instrument(usize::from(instrument), &written);
        let copy = restart_copy_of(instrument);
        if plays_instrument(image, song, copy) {
            image.set_instrument(usize::from(copy), &written);
        }
    }
}

fn plays_instrument(image: &MusicImage, song: &CompiledSong, instrument: u8) -> bool {
    (0..song.sfx.len()).any(|index| {
        image
            .track(index)
            .rows
            .iter()
            .any(|row| row.instrument == instrument)
    })
}

pub(super) fn add_losses(losses: &mut Vec<PicotronLoss>, song: &CompiledSong, project: &Project) {
    let instruments = song.instruments.iter().filter_map(|(&slot, sfx)| {
        let lost = match rebuilt_sfx_instrument(Sfx::new(sfx)) {
            None => InstrumentLoss::Placeholder,
            Some(RebuiltSfxInstrument { lost, .. }) if lost.is_empty() => return None,
            Some(RebuiltSfxInstrument { lost, .. }) => InstrumentLoss::Parts(lost),
        };
        let instrument = custom_instrument_of_slot(slot);
        Some(PicotronLoss::CustomInstrument {
            instrument,
            name: custom_instrument_name(project, instrument).map(str::to_owned),
            lost,
            first_note: first_note_on(song, slot)?,
        })
    });
    let found: Vec<PicotronLoss> = instruments.chain(filter_losses(song, project)).collect();
    for loss in found {
        if !loss.is_listed_in(losses) {
            losses.push(loss);
        }
    }
    losses.sort_by_key(PicotronLoss::listing_order);
}

fn filter_losses(song: &CompiledSong, project: &Project) -> Vec<PicotronLoss> {
    let mut origins: Vec<&SfxOrigin> = song.sfx.iter().flat_map(|sfx| &sfx.origins).collect();
    origins.sort_by_key(|origin| song_order(&place_of(origin, 0)));
    let mut losses: Vec<PicotronLoss> = Vec::new();
    for origin in origins {
        let filters = filter_names(project.phrase(origin.phrase).filters());
        if filters.is_empty() {
            continue;
        }
        let loss = PicotronLoss::Filters {
            phrase: origin.phrase,
            filters,
            first_play: place_of(origin, 0),
        };
        if !loss.is_listed_in(&losses) {
            losses.push(loss);
        }
    }
    losses
}

pub(super) fn filter_names(filters: Filters) -> Vec<&'static str> {
    [
        ("NOIZ", filters.noiz()),
        ("BUZZ", filters.buzz()),
        ("DETUNE", filters.detune() > 0),
        ("REVERB", filters.reverb() > 0),
        ("DAMPEN", filters.dampen() > 0),
    ]
    .into_iter()
    .filter_map(|(name, on)| on.then_some(name))
    .collect()
}

fn custom_instrument_name(project: &Project, instrument: u8) -> Option<&str> {
    project
        .custom_instrument(instrument)
        .and_then(|custom| custom.name.as_deref())
}

const fn song_order(place: &SongPlace) -> (usize, usize, usize, usize) {
    (
        place.chain_row.song_row,
        place.chain_row.entry,
        place.track,
        place.step_index,
    )
}

fn first_note_on(song: &CompiledSong, slot: u8) -> Option<SongPlace> {
    song.sfx
        .iter()
        .flat_map(|sfx| {
            let notes = Sfx::new(&sfx.bytes);
            sfx.origins.iter().flat_map(move |origin| {
                origin.steps.clone().filter_map(move |index| {
                    let note = notes.note(index);
                    (note.custom && note.instrument == slot)
                        .then(|| (note.volume == 0, place_of(origin, index)))
                })
            })
        })
        .min_by_key(|(silent, place)| (*silent, song_order(place)))
        .map(|(_, place)| place)
}

const fn place_of(origin: &SfxOrigin, step_index: usize) -> SongPlace {
    SongPlace {
        chain_row: origin.chain_row,
        track: origin.track,
        step_index,
    }
}
