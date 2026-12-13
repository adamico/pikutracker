use super::goat_song::written_instrument_name;
use super::instruments::{GATE, KEEP_FREQUENCY, Row, TABLE_JUMP, played_as, pulse_rows, waveform};
use super::losses::InstrumentPart;
use crate::cart::{CartNote, SFX_NOTES, Sfx};
use crate::cart_import::filters_of;
use crate::export::CompiledSong;
use crate::picotron_export::{LostPart, filter_names};
use crate::project::{MAX_VOLUME, Project, custom_instrument_of_slot};
use crate::synth::{
    FX_ARP_FAST, FX_ARP_SLOW, FX_DROP, FX_FADE_IN, FX_FADE_OUT, FX_SLIDE, FX_VIBRATO,
    INST_TRIANGLE, MIDDLE_KEY,
};
use std::collections::BTreeMap;

const LONGEST_DELAY_TICKS: u32 = 16;
const NEGATIVE_NOTE: i16 = 0x80;

const EFFECT_PARTS: [(u8, LostPart); 7] = [
    (FX_SLIDE, LostPart::Slide),
    (FX_VIBRATO, LostPart::Vibrato),
    (FX_DROP, LostPart::Drop),
    (FX_FADE_IN, LostPart::FadeIn),
    (FX_FADE_OUT, LostPart::FadeOut),
    (FX_ARP_FAST, LostPart::ArpFast),
    (FX_ARP_SLOW, LostPart::ArpSlow),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct RebuiltSound {
    pub(super) wave: Vec<Row>,
    pub(super) pulse: Vec<Row>,
    pub(super) loudest: u8,
    pub(super) lost: Vec<InstrumentPart>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct CustomSound {
    pub(super) name: Option<String>,
    pub(super) rebuilt: Option<RebuiltSound>,
}

impl CustomSound {
    pub(super) fn written_name(&self) -> String {
        written_instrument_name(self.name.as_deref().unwrap_or_default())
    }
}

pub(super) type CustomSounds = BTreeMap<u8, CustomSound>;

pub(super) fn custom_sounds(project: &Project, songs: &[CompiledSong]) -> CustomSounds {
    songs
        .iter()
        .flat_map(|song| &song.instruments)
        .map(|(&slot, bytes)| {
            let instrument = custom_instrument_of_slot(slot);
            let sfx = Sfx::new(bytes);
            let sound = CustomSound {
                name: project
                    .custom_instrument(instrument)
                    .and_then(|custom| custom.name.clone()),
                rebuilt: (!sfx.is_waveform_instrument()).then(|| rebuilt(sfx)),
            };
            (instrument, sound)
        })
        .collect()
}

fn rebuilt(sfx: Sfx<'_>) -> RebuiltSound {
    let speed = u32::from(sfx.speed().max(1));
    let (loop_start, loop_end) = (usize::from(sfx.loop_start()), usize::from(sfx.loop_end()));
    let loops = loop_start < loop_end;
    let notes: Vec<CartNote> = if loops {
        (0..loop_end.min(SFX_NOTES))
            .map(|index| sfx.note(index))
            .collect()
    } else {
        let played: Vec<CartNote> = (0..sfx.played_length())
            .map(|index| sfx.note(index))
            .collect();
        let heard = played
            .iter()
            .rposition(|note| note.volume > 0)
            .map_or(0, |last| last + 1);
        played[..heard].to_vec()
    };
    let first_step_is_short = speed > 1;
    let mut wave = waveform(INST_TRIANGLE);
    let mut rows: Vec<Row> = Vec::new();
    let mut starts: Vec<usize> = Vec::new();
    let mut run: Option<(Row, u32)> = None;
    let mut run_start = 0;
    for (index, note) in notes.iter().enumerate() {
        let ticks = if index == 0 {
            (speed - 1).max(1)
        } else {
            speed
        };
        let first = first_row(*note, &mut wave);
        let starts_a_run = (index == 1 && first_step_is_short) || (loops && index == loop_start);
        match &mut run {
            Some((known, run_ticks)) if *known == first && !starts_a_run => *run_ticks += ticks,
            _ => {
                if let Some((known, run_ticks)) = run.replace((first, ticks)) {
                    rows.extend(held_rows(known, run_ticks));
                }
                run_start = rows.len();
            }
        }
        starts.push(run_start);
    }
    if let Some((known, run_ticks)) = run {
        rows.extend(held_rows(known, run_ticks));
    }
    if loops && loop_start < notes.len() {
        let target = if loop_start == 0 && first_step_is_short {
            let full_first_step = rows.len();
            rows.extend(held_rows(first_row(notes[0], &mut wave), speed));
            starts.get(1).copied().unwrap_or(full_first_step)
        } else {
            starts[loop_start]
        };
        let target = u8::try_from(target + 1).unwrap_or(u8::MAX);
        rows.push((TABLE_JUMP, target));
    } else {
        rows.push((wave & !GATE, KEEP_FREQUENCY));
        rows.push((TABLE_JUMP, 0));
    }
    let audible: Vec<CartNote> = notes
        .iter()
        .copied()
        .filter(|note| note.volume > 0)
        .collect();
    RebuiltSound {
        wave: rows,
        pulse: audible
            .iter()
            .map(|note| pulse_rows(note.instrument))
            .find(|rows| !rows.is_empty())
            .unwrap_or_default()
            .to_vec(),
        loudest: audible.iter().map(|note| note.volume).max().unwrap_or(0),
        lost: lost_parts(sfx, &audible),
    }
}

fn first_row(note: CartNote, wave: &mut u8) -> Row {
    if note.volume == 0 {
        (*wave & !GATE, KEEP_FREQUENCY)
    } else {
        *wave = waveform(note.instrument);
        (*wave, relative_note(note.pitch))
    }
}

fn held_rows(first: Row, ticks: u32) -> Vec<Row> {
    let mut rows = vec![first];
    let mut left = ticks - 1;
    while left > 0 {
        let held = left.min(LONGEST_DELAY_TICKS);
        rows.push((
            u8::try_from(held - 1).expect("a delay fits a nibble"),
            KEEP_FREQUENCY,
        ));
        left -= held;
    }
    rows
}

fn relative_note(pitch: u8) -> u8 {
    let offset = i16::from(pitch) - MIDDLE_KEY;
    let written = if offset < 0 {
        NEGATIVE_NOTE + offset
    } else {
        offset
    };
    u8::try_from(written).expect("a relative note fits a byte")
}

fn lost_parts(sfx: Sfx<'_>, audible: &[CartNote]) -> Vec<InstrumentPart> {
    let effects = EFFECT_PARTS
        .into_iter()
        .filter(|(effect, _)| audible.iter().any(|note| note.effect == *effect))
        .map(|(_, part)| InstrumentPart::Lost(part));
    let mut substituted: Vec<u8> = audible
        .iter()
        .map(|note| note.instrument)
        .filter(|instrument| played_as(*instrument).is_some())
        .collect();
    substituted.sort_unstable();
    substituted.dedup();
    let substitutions = substituted.into_iter().filter_map(|instrument| {
        played_as(instrument).map(|played_as| InstrumentPart::PlayedAs {
            instrument,
            played_as,
        })
    });
    let volumes = audible
        .iter()
        .any(|note| note.volume != audible[0].volume)
        .then_some(InstrumentPart::Volumes);
    let mut widths: Vec<&[Row]> = audible
        .iter()
        .map(|note| pulse_rows(note.instrument))
        .filter(|rows| !rows.is_empty())
        .collect();
    widths.sort_unstable();
    widths.dedup();
    let pulse_widths = (widths.len() > 1).then_some(InstrumentPart::PulseWidths);
    let filters = filter_names(filters_of(sfx))
        .into_iter()
        .map(|name| InstrumentPart::Lost(LostPart::Filter(name)));
    effects
        .chain(substitutions)
        .chain(volumes)
        .chain(pulse_widths)
        .chain(filters)
        .collect()
}

pub(super) fn full_step_volume() -> u8 {
    u8::try_from(MAX_VOLUME).expect("volumes fit a byte")
}
