use super::instruments::{BuiltInInstrument, TRIANGLE_INSTRUMENT, built_in_instrument};
use super::sfx_instrument::{RebuiltSfxInstrument, RebuiltSfxInstruments, restart_copy_of};
use crate::cart::Sfx;
use crate::export::{CompiledLoosePhrases, CompiledSong, first_plays};
use crate::picotron_cart::{MusicImage, PicotronEnvelope};
use crate::project::{
    Filters, PhraseId, PhraseStep, Project, SongPlace, custom_instrument_of_slot,
};
use std::collections::BTreeSet;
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
    LastEnvelopeNoteFades,
    ArpFast,
    ArpSlow,
    Restart,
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
            Self::LastEnvelopeNoteFades => {
                write!(formatter, "NOTE {} FADES", PicotronEnvelope::VALUES)
            }
            Self::ArpFast => formatter.write_str("ARP FAST"),
            Self::ArpSlow => formatter.write_str("ARP SLOW"),
            Self::Restart => formatter.write_str("RESTART"),
            Self::Filter(name) => formatter.write_str(name),
            Self::Speed => formatter.write_str("SPEED"),
            Self::NotesPastEnvelope => {
                write!(formatter, "NOTES PAST {}", PicotronEnvelope::VALUES)
            }
        }
    }
}

impl LostPart {
    const fn is_on_its_own_notes(self) -> bool {
        matches!(
            self,
            Self::Slide
                | Self::Vibrato
                | Self::Drop
                | Self::FadeIn
                | Self::FadeOut
                | Self::LastEnvelopeNoteFades
                | Self::ArpFast
                | Self::ArpSlow
        )
    }
}

fn add_restart(parts: &mut Vec<LostPart>) {
    if !parts.contains(&LostPart::Restart) {
        let after_its_own_notes = parts
            .iter()
            .take_while(|part| part.is_on_its_own_notes())
            .count();
        parts.insert(after_its_own_notes, LostPart::Restart);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LossPlace {
    Song(SongPlace),
    LoosePhrase(PhraseStep),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PicotronLoss {
    CustomInstrument {
        instrument: u8,
        name: Option<String>,
        lost: InstrumentLoss,
        first_note: LossPlace,
    },
    Filters {
        phrase: PhraseId,
        filters: Vec<&'static str>,
        first_play: LossPlace,
    },
}

impl PicotronLoss {
    pub const fn place(&self) -> LossPlace {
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

    fn listed_in<'a>(&self, losses: &'a mut [Self]) -> Option<&'a mut Self> {
        losses.iter_mut().find(|listed| match (self, &**listed) {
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

    fn loses_restart(&self) -> bool {
        matches!(
            self,
            Self::CustomInstrument {
                lost: InstrumentLoss::Parts(parts),
                ..
            } if parts.contains(&LostPart::Restart)
        )
    }

    fn add_restart(&mut self) {
        if let Self::CustomInstrument {
            lost: InstrumentLoss::Parts(parts),
            ..
        } = self
        {
            add_restart(parts);
        }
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
    rebuilt: &RebuiltSfxInstruments,
    project: &Project,
) {
    for (&slot, rebuilt) in rebuilt {
        let instrument = custom_instrument_of_slot(slot);
        let mut written = rebuilt.as_ref().map_or_else(
            || built_in_instrument(&PLACEHOLDER),
            |rebuilt| rebuilt.instrument.clone(),
        );
        written.set_name(custom_instrument_name(project, instrument).unwrap_or_default());
        image.set_instrument(usize::from(instrument), &written);
        let copy = restart_copy_of(instrument);
        if image.plays_instrument(copy) {
            image.set_instrument(usize::from(copy), &written);
        }
    }
}

pub(super) fn add_losses(
    losses: &mut Vec<PicotronLoss>,
    song: &CompiledSong,
    rebuilt: &RebuiltSfxInstruments,
    carried_restarts: &BTreeSet<u8>,
    project: &Project,
) {
    let first_note = |slot| first_note_on(song, slot).map(LossPlace::Song);
    let found = instrument_losses(rebuilt, carried_restarts, project, first_note)
        .chain(filter_losses(song, project))
        .collect();
    list_losses(losses, found);
}

pub(super) fn add_loose_phrase_losses(
    losses: &mut Vec<PicotronLoss>,
    loose: &CompiledLoosePhrases,
    rebuilt: &RebuiltSfxInstruments,
    carried_restarts: &BTreeSet<u8>,
    project: &Project,
) {
    let first_note = |slot| first_loose_note_on(loose, slot, project).map(LossPlace::LoosePhrase);
    let found = instrument_losses(rebuilt, carried_restarts, project, first_note)
        .chain(loose_filter_losses(loose, project))
        .collect();
    list_losses(losses, found);
}

fn instrument_losses<'a>(
    rebuilt: &'a RebuiltSfxInstruments,
    carried_restarts: &'a BTreeSet<u8>,
    project: &'a Project,
    first_note: impl Fn(u8) -> Option<LossPlace> + 'a,
) -> impl Iterator<Item = PicotronLoss> + 'a {
    rebuilt.iter().filter_map(move |(&slot, rebuilt)| {
        let lost = match rebuilt {
            None => InstrumentLoss::Placeholder,
            Some(RebuiltSfxInstrument { lost, .. }) => {
                let mut lost = lost.clone();
                if carried_restarts.contains(&slot) {
                    add_restart(&mut lost);
                }
                if lost.is_empty() {
                    return None;
                }
                InstrumentLoss::Parts(lost)
            }
        };
        let instrument = custom_instrument_of_slot(slot);
        Some(PicotronLoss::CustomInstrument {
            instrument,
            name: custom_instrument_name(project, instrument).map(str::to_owned),
            lost,
            first_note: first_note(slot)?,
        })
    })
}

fn list_losses(losses: &mut Vec<PicotronLoss>, found: Vec<PicotronLoss>) {
    for loss in found {
        match loss.listed_in(losses) {
            None => losses.push(loss),
            Some(listed) if loss.loses_restart() => listed.add_restart(),
            Some(_) => {}
        }
    }
    losses.sort_by_key(PicotronLoss::listing_order);
}

fn filter_losses(song: &CompiledSong, project: &Project) -> Vec<PicotronLoss> {
    first_plays(song.sfx.iter().flat_map(|sfx| &sfx.origins))
        .into_iter()
        .filter_map(|origin| filter_loss(project, origin.phrase, LossPlace::Song(origin.place(0))))
        .collect()
}

fn loose_filter_losses(loose: &CompiledLoosePhrases, project: &Project) -> Vec<PicotronLoss> {
    loose
        .sfx
        .iter()
        .filter_map(|&(phrase, _)| {
            filter_loss(
                project,
                phrase,
                LossPlace::LoosePhrase(PhraseStep::first(phrase)),
            )
        })
        .collect()
}

fn filter_loss(project: &Project, phrase: PhraseId, first_play: LossPlace) -> Option<PicotronLoss> {
    let filters = filter_names(project.phrase(phrase).filters());
    (!filters.is_empty()).then_some(PicotronLoss::Filters {
        phrase,
        filters,
        first_play,
    })
}

pub(crate) fn filter_names(filters: Filters) -> Vec<&'static str> {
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

fn first_note_on(song: &CompiledSong, slot: u8) -> Option<SongPlace> {
    song.sfx
        .iter()
        .flat_map(|sfx| {
            let notes = Sfx::new(&sfx.bytes);
            sfx.origins.iter().flat_map(move |origin| {
                origin.steps.clone().filter_map(move |index| {
                    let note = notes.note(index);
                    (note.custom && note.instrument == slot)
                        .then(|| (note.volume == 0, origin.place(index)))
                })
            })
        })
        .min_by_key(|(silent, place)| (*silent, place.song_order()))
        .map(|(_, place)| place)
}

fn first_loose_note_on(
    loose: &CompiledLoosePhrases,
    slot: u8,
    project: &Project,
) -> Option<PhraseStep> {
    loose
        .sfx
        .iter()
        .flat_map(|(phrase, bytes)| {
            let notes = Sfx::new(bytes);
            (0..project.phrase(*phrase).stored_length()).filter_map(move |step_index| {
                let note = notes.note(step_index);
                (note.custom && note.instrument == slot).then_some((
                    note.volume == 0,
                    PhraseStep {
                        phrase: *phrase,
                        step_index,
                    },
                ))
            })
        })
        .min_by_key(|(silent, place)| (*silent, place.phrase.number(), place.step_index))
        .map(|(_, place)| place)
}
