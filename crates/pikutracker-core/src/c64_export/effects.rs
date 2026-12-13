use super::instruments::TABLE_JUMP;
use super::translate::PITCH_OFFSET;
use crate::project::{ARPEGGIO_GROUP, SEMITONES_PER_OCTAVE};

const TONE_PORTAMENTO: u8 = 3;
const PORTAMENTO_DOWN: u8 = 2;
const VIBRATO: u8 = 4;
const WAVE_POINTER: u8 = 8;
const TIE: u8 = 0;
const FIXED_VIBRATO: (u8, u8) = (0x86, 0x04);
const ABSOLUTE_NOTE: u8 = 0x80;
const LOWEST_DOWN: i16 = -0x20;
const HIGHEST_UP: i16 = 0x60;
const RELATIVE_NOTES: i16 = 0x80;

const PAL_CLOCK: f64 = 985_248.0;
const FREQUENCY_UNITS: f64 = 16_777_216.0;
const A4_NOTE: f64 = 57.0;
const DEFAULT_A4: f64 = 440.0;
const PACKED_A4: f64 = 423.9;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Effect {
    Slide(u16),
    Vibrato,
    Drop(u16),
    Tie,
    Arpeggio(Arpeggio),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Arpeggio {
    first: (u8, u8),
    switch: (u8, u8),
    cycle: [(u8, u8); ARPEGGIO_GROUP],
}

impl Arpeggio {
    pub(super) fn new(
        wave: u8,
        note: u8,
        pitches: [u8; ARPEGGIO_GROUP],
        start_tick: u32,
        ticks_per_pitch: u32,
    ) -> Self {
        let at = |tick: u32| {
            let pitch = pitches[((start_tick + tick) / ticks_per_pitch) as usize % ARPEGGIO_GROUP];
            relative_to(note, pitch).unwrap_or(ABSOLUTE_NOTE + PITCH_OFFSET + pitch)
        };
        let delay = |ticks: u32| u8::try_from(ticks).expect("a wavetable delay fits a byte");
        let switch_tick = 1 + ticks_per_pitch - (start_tick + 1) % ticks_per_pitch;
        Self {
            first: (wave, at(1)),
            switch: (delay(switch_tick - 2), at(switch_tick)),
            cycle: std::array::from_fn(|index| {
                (
                    delay(ticks_per_pitch - 1),
                    at(switch_tick + (index as u32 + 1) * ticks_per_pitch),
                )
            }),
        }
    }

    fn program(self, first_row: usize) -> Vec<(u8, u8)> {
        let cycle_row = u8::try_from(first_row + 3).unwrap_or(u8::MAX);
        [self.first, self.switch]
            .into_iter()
            .chain(self.cycle)
            .chain([(TABLE_JUMP, cycle_row)])
            .collect()
    }
}

fn relative_to(note: u8, pitch: u8) -> Option<u8> {
    let offset = i16::from(pitch) - i16::from(note);
    let written = match offset {
        LOWEST_DOWN..0 => RELATIVE_NOTES + offset,
        0..HIGHEST_UP => offset,
        _ => return None,
    };
    u8::try_from(written).ok()
}

pub(super) fn slide(from: u8, to: u8, active_ticks: u32) -> Effect {
    let distance = (frequency(to, DEFAULT_A4) - frequency(from, DEFAULT_A4)).abs();
    Effect::Slide(speed(distance / f64::from(active_ticks), f64::ceil))
}

pub(super) fn drop(pitch: u8, step_ticks: u32, active_ticks: u32) -> Effect {
    let fall = frequency(pitch, PACKED_A4) * f64::from(step_ticks - 1);
    Effect::Drop(speed(
        fall / f64::from(step_ticks * active_ticks),
        f64::floor,
    ))
}

fn frequency(pitch: u8, a4: f64) -> f64 {
    let note = f64::from(pitch + PITCH_OFFSET);
    (a4 * FREQUENCY_UNITS / PAL_CLOCK * ((note - A4_NOTE) / f64::from(SEMITONES_PER_OCTAVE)).exp2())
        .round()
}

fn speed(per_tick: f64, rounded: fn(f64) -> f64) -> u16 {
    rounded(per_tick).clamp(0.0, f64::from(i16::MAX)) as u16
}

pub(super) struct EffectTables {
    pub(super) speed: Vec<(u8, u8)>,
    pub(super) wave: Vec<(u8, u8)>,
    arpeggios: Vec<(Arpeggio, usize)>,
}

impl EffectTables {
    pub(super) const fn new(wave: Vec<(u8, u8)>) -> Self {
        Self {
            speed: Vec::new(),
            wave,
            arpeggios: Vec::new(),
        }
    }

    pub(super) fn command(&mut self, effect: Effect) -> (u8, u8) {
        match effect {
            Effect::Slide(speed) => (TONE_PORTAMENTO, self.speed_row(speed.to_be_bytes().into())),
            Effect::Drop(speed) => (PORTAMENTO_DOWN, self.speed_row(speed.to_be_bytes().into())),
            Effect::Vibrato => (VIBRATO, self.speed_row(FIXED_VIBRATO)),
            Effect::Tie => (TONE_PORTAMENTO, TIE),
            Effect::Arpeggio(arpeggio) => (WAVE_POINTER, self.arpeggio_row(arpeggio)),
        }
    }

    fn speed_row(&mut self, entry: (u8, u8)) -> u8 {
        let index = self
            .speed
            .iter()
            .position(|known| *known == entry)
            .unwrap_or_else(|| {
                self.speed.push(entry);
                self.speed.len() - 1
            });
        table_pointer(index)
    }

    pub(super) fn last_arpeggio(&self) -> Option<Arpeggio> {
        self.arpeggios.last().map(|(arpeggio, _)| *arpeggio)
    }

    fn arpeggio_row(&mut self, arpeggio: Arpeggio) -> u8 {
        let index = self
            .arpeggios
            .iter()
            .find(|(known, _)| *known == arpeggio)
            .map(|(_, index)| *index)
            .unwrap_or_else(|| {
                let index = self.wave.len();
                self.wave.extend(arpeggio.program(index));
                self.arpeggios.push((arpeggio, index));
                index
            });
        table_pointer(index)
    }
}

fn table_pointer(index: usize) -> u8 {
    u8::try_from(index + 1).unwrap_or(u8::MAX)
}
