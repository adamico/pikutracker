use super::goat_song::GoatInstrument;
use super::losses::{C64Loss, CustomInstrumentLoss};
use super::sfx_instrument::{CustomSounds, full_step_volume};
use crate::cart::CartNote;
use crate::project::{MAX_VOLUME, SongPlace, custom_instrument_of_slot};
use crate::synth::{
    FX_FADE_IN, FX_FADE_OUT, INST_NOISE, INST_ORGAN, INST_PHASER, INST_PULSE, INST_SAW,
    INST_SQUARE, INST_TILTED_SAW, INST_TRIANGLE,
};
use std::cmp::Reverse;
use std::collections::BTreeMap;

const MAX_INSTRUMENTS: usize = 63;

const TRIANGLE_INSTRUMENT: u8 = 0;
const LOUDEST_SUSTAIN: u32 = 0xF;
pub(super) type Row = (u8, u8);

pub(super) const TABLE_JUMP: u8 = 0xFF;
const STOP: Row = (TABLE_JUMP, 0x00);
const TRIANGLE_WAVE: u8 = 0x11;
const SAW_WAVE: u8 = 0x21;
const PULSE_WAVE: u8 = 0x41;
const NOISE_WAVE: u8 = 0x81;
const HALF_WIDTH: [Row; 2] = [(0x88, 0x00), STOP];
const PICO_8_PULSE_WIDTH: [Row; 2] = [(0x85, 0x00), STOP];
const PHASER_SWEEP: [Row; 4] = [(0x88, 0x00), (0x20, 0xD0), (0x20, 0x30), (TABLE_JUMP, 0x02)];
pub(super) const GATE: u8 = 0x01;
pub(super) const KEEP_FREQUENCY: u8 = 0x80;
const WAVEFORMS: std::ops::Range<u8> = 0x10..0xE0;
const PLAYER_CALLS_PER_SECOND: f64 = 1_022_727.0 / 8547.0;
const ATTACK_MILLISECONDS: [f64; 16] = [
    2.0, 8.0, 16.0, 24.0, 38.0, 56.0, 68.0, 80.0, 100.0, 250.0, 500.0, 800.0, 1000.0, 3000.0,
    5000.0, 8000.0,
];
const RELEASE_MILLISECONDS: [f64; 16] = [
    6.0, 24.0, 48.0, 72.0, 114.0, 168.0, 204.0, 240.0, 300.0, 750.0, 1500.0, 2400.0, 3000.0,
    9000.0, 15000.0, 24000.0,
];
const TRIANGLE: GoatInstrument = GoatInstrument {
    attack_decay: 0x00,
    sustain_release: 0xF0,
    wave_pointer: 1,
    pulse_pointer: 0,
    gate_timer: 2,
    first_wave: 0x09,
    name: String::new(),
};

pub(super) const fn played_as(instrument: u8) -> Option<u8> {
    match instrument {
        INST_TILTED_SAW => Some(INST_SAW),
        INST_ORGAN => Some(INST_TRIANGLE),
        INST_PHASER => Some(INST_PULSE),
        _ => None,
    }
}

pub(super) const fn waveform(instrument: u8) -> u8 {
    match instrument {
        INST_TILTED_SAW | INST_SAW => SAW_WAVE,
        INST_SQUARE | INST_PULSE | INST_PHASER => PULSE_WAVE,
        INST_NOISE => NOISE_WAVE,
        _ => TRIANGLE_WAVE,
    }
}

pub(super) const fn pulse_rows(instrument: u8) -> &'static [Row] {
    match instrument {
        INST_SQUARE => &HALF_WIDTH,
        INST_PULSE => &PICO_8_PULSE_WIDTH,
        INST_PHASER => &PHASER_SWEEP,
        _ => &[],
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Sound {
    instrument: u8,
    fade: Fade,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Fade {
    Held,
    In { attack: u8 },
    Out { release: u8 },
}

fn nearest_nibble(milliseconds: &[f64; 16], step_ticks: u32) -> u8 {
    let step = f64::from(step_ticks) * 1000.0 / PLAYER_CALLS_PER_SECOND;
    let nearest = (0..milliseconds.len())
        .min_by(|left, right| {
            (milliseconds[*left] - step)
                .abs()
                .total_cmp(&(milliseconds[*right] - step).abs())
        })
        .unwrap_or_default();
    u8::try_from(nearest).expect("an envelope nibble fits a byte")
}

impl Sound {
    const fn is_custom(self) -> bool {
        self.instrument >= custom_instrument_of_slot(0)
    }

    pub(super) fn wave(self, customs: &CustomSounds) -> u8 {
        self.timbre(customs).wave[0].0
    }

    const fn held(self) -> Self {
        Self {
            instrument: self.instrument,
            fade: Fade::Held,
        }
    }

    fn timbre(self, customs: &CustomSounds) -> Timbre {
        let custom = customs.get(&self.instrument).filter(|_| self.is_custom());
        let timbre = match custom {
            Some(custom) => custom.rebuilt.as_ref().map_or_else(
                || Timbre::built_in(TRIANGLE_INSTRUMENT, custom.written_name()),
                |rebuilt| Timbre {
                    wave: rebuilt.wave.clone(),
                    pulse: rebuilt.pulse.clone(),
                    loudest: rebuilt.loudest,
                    name: custom.written_name(),
                },
            ),
            None if self.is_custom() => Timbre::built_in(TRIANGLE_INSTRUMENT, String::new()),
            None => Timbre::built_in(self.instrument, String::new()),
        };
        match self.fade {
            Fade::Out { .. } => timbre.gated_off_after_its_first_row(),
            Fade::Held | Fade::In { .. } => timbre,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Timbre {
    wave: Vec<Row>,
    pulse: Vec<Row>,
    loudest: u8,
    name: String,
}

impl Timbre {
    fn built_in(instrument: u8, name: String) -> Self {
        Self {
            wave: vec![(waveform(instrument), 0x00), STOP],
            pulse: pulse_rows(instrument).to_vec(),
            loudest: full_step_volume(),
            name,
        }
    }

    fn gated_off_after_its_first_row(mut self) -> Self {
        let is_waveform = |row: &Row| WAVEFORMS.contains(&row.0);
        if self.wave[1..].iter().any(is_waveform) {
            for row in self.wave[1..].iter_mut().filter(|row| is_waveform(row)) {
                row.0 &= !GATE;
            }
        } else {
            let first = self.wave[0];
            self.wave.insert(1, (first.0 & !GATE, KEEP_FREQUENCY));
        }
        self
    }
}

#[derive(Clone, Debug, Default)]
struct Table {
    rows: Vec<(u8, u8)>,
    placed: Vec<(Vec<(u8, u8)>, u8)>,
}

impl Table {
    fn place(&mut self, rows: &[(u8, u8)]) -> u8 {
        if rows.is_empty() {
            return 0;
        }
        if let Some((_, pointer)) = self.placed.iter().find(|(known, _)| known == rows) {
            return *pointer;
        }
        let offset = self.rows.len();
        self.rows
            .extend(rows.iter().map(|&(left, right)| match (left, right) {
                (TABLE_JUMP, 0) => (left, right),
                (TABLE_JUMP, target) => (left, written_row(usize::from(target) + offset)),
                row => row,
            }));
        let pointer = written_row(offset + 1);
        self.placed.push((rows.to_vec(), pointer));
        pointer
    }
}

fn written_row(row: usize) -> u8 {
    u8::try_from(row).unwrap_or(u8::MAX)
}

#[derive(Clone, Debug)]
struct Placed {
    wave: u8,
    pulse: u8,
    loudest: u8,
    name: String,
}

#[derive(Clone, Debug, Default)]
struct SoundTables {
    wave: Table,
    pulse: Table,
    placed: BTreeMap<Sound, Placed>,
}

impl SoundTables {
    fn new(voicings: &[Voicing], customs: &CustomSounds) -> Self {
        let mut tables = Self::default();
        for voicing in voicings {
            if tables.placed.contains_key(&voicing.sound) {
                continue;
            }
            let timbre = voicing.sound.timbre(customs);
            let placed = Placed {
                wave: tables.wave.place(&timbre.wave),
                pulse: tables.pulse.place(&timbre.pulse),
                loudest: timbre.loudest,
                name: timbre.name,
            };
            tables.placed.insert(voicing.sound, placed);
        }
        tables
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Voicing {
    sound: Sound,
    volume: u8,
}

impl Voicing {
    pub(super) fn of(note: CartNote, step_ticks: u32) -> Self {
        let instrument = if note.custom {
            custom_instrument_of_slot(note.instrument)
        } else {
            note.instrument
        };
        let fade = match note.effect {
            FX_FADE_IN => Fade::In {
                attack: nearest_nibble(&ATTACK_MILLISECONDS, step_ticks),
            },
            FX_FADE_OUT => Fade::Out {
                release: nearest_nibble(&RELEASE_MILLISECONDS, step_ticks),
            },
            _ => Fade::Held,
        };
        Self {
            sound: Sound { instrument, fade },
            volume: note.volume,
        }
    }

    pub(super) const fn sound(self) -> Sound {
        self.sound
    }

    fn loudest(sound: Sound) -> Self {
        Self {
            sound,
            volume: u8::try_from(MAX_VOLUME).expect("volumes fit a byte"),
        }
    }

    fn instrument(self, tables: &SoundTables) -> GoatInstrument {
        let placed = &tables.placed[&self.sound];
        let sustain = sustain_level(self.volume, placed.loudest) << 4;
        let (attack_decay, sustain_release) = match self.sound.fade {
            Fade::Held => (TRIANGLE.attack_decay, sustain),
            Fade::In { attack } => (attack << 4, sustain),
            Fade::Out { release } => (TRIANGLE.attack_decay, sustain | release),
        };
        GoatInstrument {
            attack_decay,
            sustain_release,
            wave_pointer: placed.wave,
            pulse_pointer: placed.pulse,
            name: placed.name.clone(),
            ..TRIANGLE
        }
    }
}

fn sustain_level(volume: u8, step_volume: u8) -> u8 {
    let loudest = MAX_VOLUME.unsigned_abs() * MAX_VOLUME.unsigned_abs();
    let level =
        (LOUDEST_SUSTAIN * u32::from(volume) * u32::from(step_volume) + loudest / 2) / loudest;
    u8::try_from(level).expect("a sustain level fits a nibble")
}

#[derive(Clone, Copy, Debug)]
struct Use {
    count: usize,
    first_note: SongPlace,
}

#[derive(Clone, Debug, Default)]
pub(super) struct VoicingUses {
    uses: BTreeMap<Voicing, Use>,
}

impl VoicingUses {
    pub(super) fn record(&mut self, voicing: Voicing, place: SongPlace) {
        let used = self.uses.entry(voicing).or_insert(Use {
            count: 0,
            first_note: place,
        });
        used.count += 1;
        if place.song_order() < used.first_note.song_order() {
            used.first_note = place;
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Fold {
    into: Voicing,
    first_note: SongPlace,
}

#[derive(Clone, Debug)]
pub(super) struct InstrumentTable {
    voicings: Vec<Voicing>,
    folds: BTreeMap<Voicing, Fold>,
    tables: SoundTables,
    substitutions: Vec<C64Loss>,
    custom_losses: Vec<C64Loss>,
}

impl InstrumentTable {
    pub(super) fn new(uses: &VoicingUses, customs: &CustomSounds) -> Self {
        let mut kept: BTreeMap<Voicing, usize> = uses
            .uses
            .iter()
            .map(|(voicing, used)| (*voicing, used.count))
            .collect();
        let mut folds: BTreeMap<Voicing, Fold> = BTreeMap::new();
        while kept.len() > MAX_INSTRUMENTS {
            let Some((from, into)) = least_used_fold(&kept) else {
                break;
            };
            let count = kept.remove(&from).unwrap_or_default();
            *kept.entry(into).or_default() += count;
            for fold in folds.values_mut().filter(|fold| fold.into == from) {
                fold.into = into;
            }
            folds.insert(
                from,
                Fold {
                    into,
                    first_note: uses.uses[&from].first_note,
                },
            );
        }
        let mut voicings: Vec<Voicing> = kept.into_keys().collect();
        if voicings.is_empty() {
            voicings.push(Voicing::loudest(Sound {
                instrument: TRIANGLE_INSTRUMENT,
                fade: Fade::Held,
            }));
        }
        let tables = SoundTables::new(&voicings, customs);
        Self {
            voicings,
            folds,
            tables,
            substitutions: substitutions(uses),
            custom_losses: custom_losses(uses, customs),
        }
    }

    pub(super) fn number(&self, voicing: Voicing) -> u8 {
        let played = self.folds.get(&voicing).map_or(voicing, |fold| fold.into);
        let index = self
            .voicings
            .iter()
            .position(|known| *known == played)
            .expect("every played voicing has an instrument");
        u8::try_from(index + 1).expect("instrument numbers fit a byte")
    }

    pub(super) fn instruments(&self) -> Vec<GoatInstrument> {
        self.voicings
            .iter()
            .map(|voicing| voicing.instrument(&self.tables))
            .collect()
    }

    pub(super) fn wave_table(&self) -> Vec<(u8, u8)> {
        self.tables.wave.rows.clone()
    }

    pub(super) fn pulse_table(&self) -> Vec<(u8, u8)> {
        self.tables.pulse.rows.clone()
    }

    pub(super) fn losses(&self) -> Vec<C64Loss> {
        let mut losses: Vec<C64Loss> = self
            .folds
            .iter()
            .map(|(from, fold)| C64Loss::FoldedVolume {
                instrument: from.sound.instrument,
                volume: from.volume,
                played_at: fold.into.volume,
                first_note: fold.first_note,
            })
            .collect();
        losses.sort_by_key(|loss| loss.place().song_order());
        let mut all = self.substitutions.clone();
        all.extend(self.custom_losses.iter().cloned());
        all.extend(losses);
        all
    }
}

fn first_notes(uses: &VoicingUses) -> BTreeMap<Sound, SongPlace> {
    let mut first_notes: BTreeMap<Sound, SongPlace> = BTreeMap::new();
    for (voicing, used) in &uses.uses {
        let first = first_notes
            .entry(voicing.sound.held())
            .or_insert(used.first_note);
        if used.first_note.song_order() < first.song_order() {
            *first = used.first_note;
        }
    }
    first_notes
}

fn custom_losses(uses: &VoicingUses, customs: &CustomSounds) -> Vec<C64Loss> {
    let mut losses: Vec<C64Loss> = first_notes(uses)
        .into_iter()
        .filter(|(sound, _)| sound.is_custom())
        .filter_map(|(sound, first_note)| {
            let custom = customs.get(&sound.instrument)?;
            let lost = match &custom.rebuilt {
                None => CustomInstrumentLoss::Placeholder,
                Some(rebuilt) if rebuilt.lost.is_empty() => return None,
                Some(rebuilt) => CustomInstrumentLoss::Parts(rebuilt.lost.clone()),
            };
            Some(C64Loss::CustomInstrument {
                instrument: sound.instrument,
                name: custom.name.clone(),
                lost,
                first_note,
            })
        })
        .collect();
    losses.sort_by_key(|loss| loss.place().song_order());
    losses
}

fn substitutions(uses: &VoicingUses) -> Vec<C64Loss> {
    let mut losses: Vec<C64Loss> = first_notes(uses)
        .into_iter()
        .filter(|(sound, _)| !sound.is_custom())
        .filter_map(|(sound, first_note)| {
            played_as(sound.instrument).map(|played_as| C64Loss::SubstitutedInstrument {
                instrument: sound.instrument,
                played_as,
                first_note,
            })
        })
        .collect();
    losses.sort_by_key(|loss| loss.place().song_order());
    losses
}

fn least_used_fold(kept: &BTreeMap<Voicing, usize>) -> Option<(Voicing, Voicing)> {
    kept.iter()
        .filter_map(|(voicing, count)| {
            nearest_volume(kept, *voicing).map(|into| ((*count, *voicing), into))
        })
        .min_by_key(|(order, _)| *order)
        .map(|((_, from), into)| (from, into))
}

fn nearest_volume(kept: &BTreeMap<Voicing, usize>, voicing: Voicing) -> Option<Voicing> {
    kept.keys()
        .filter(|other| other.sound == voicing.sound && other.volume != voicing.volume)
        .min_by_key(|other| (other.volume.abs_diff(voicing.volume), Reverse(other.volume)))
        .copied()
}
