use super::goat_song::GoatInstrument;
use super::losses::C64Loss;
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
type Row = (u8, u8);

const TABLE_JUMP: u8 = 0xFF;
const STOP: (u8, u8) = (TABLE_JUMP, 0x00);
const TRIANGLE_WAVE: [(u8, u8); 2] = [(0x11, 0x00), STOP];
const SAW_WAVE: [(u8, u8); 2] = [(0x21, 0x00), STOP];
const PULSE_WAVE: [(u8, u8); 2] = [(0x41, 0x00), STOP];
const NOISE_WAVE: [(u8, u8); 2] = [(0x81, 0x00), STOP];
const HALF_WIDTH: [(u8, u8); 2] = [(0x88, 0x00), STOP];
const PICO_8_PULSE_WIDTH: [(u8, u8); 2] = [(0x85, 0x00), STOP];
const PHASER_SWEEP: [(u8, u8); 4] = [(0x88, 0x00), (0x20, 0xD0), (0x20, 0x30), (TABLE_JUMP, 0x02)];
const GATE: u8 = 0x01;
const KEEP_FREQUENCY: u8 = 0x80;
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
};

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
    pub(super) fn wave(self) -> u8 {
        self.timbre().wave[0].0
    }

    const fn held(self) -> Self {
        Self {
            instrument: self.instrument,
            fade: Fade::Held,
        }
    }

    const fn played_as(self) -> Option<u8> {
        match self.instrument {
            INST_TILTED_SAW => Some(INST_SAW),
            INST_ORGAN => Some(INST_TRIANGLE),
            INST_PHASER => Some(INST_PULSE),
            _ => None,
        }
    }

    fn timbre(self) -> Timbre {
        let (wave, pulse): (&[Row], &[Row]) = match self.instrument {
            INST_TILTED_SAW | INST_SAW => (&SAW_WAVE, &[]),
            INST_SQUARE => (&PULSE_WAVE, &HALF_WIDTH),
            INST_PULSE => (&PULSE_WAVE, &PICO_8_PULSE_WIDTH),
            INST_NOISE => (&NOISE_WAVE, &[]),
            INST_PHASER => (&PULSE_WAVE, &PHASER_SWEEP),
            INST_TRIANGLE | INST_ORGAN => (&TRIANGLE_WAVE, &[]),
            _ => (&TRIANGLE_WAVE, &[]),
        };
        let wave = match (self.fade, wave) {
            (Fade::Out { .. }, [first, stop]) => {
                vec![*first, (first.0 & !GATE, KEEP_FREQUENCY), *stop]
            }
            _ => wave.to_vec(),
        };
        Timbre {
            wave,
            pulse: pulse.to_vec(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Timbre {
    wave: Vec<(u8, u8)>,
    pulse: Vec<(u8, u8)>,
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
        let offset = u8::try_from(self.rows.len()).expect("table rows fit a byte");
        self.rows
            .extend(rows.iter().map(|&(left, right)| match (left, right) {
                (TABLE_JUMP, 0) => (left, right),
                (TABLE_JUMP, target) => (left, target + offset),
                row => row,
            }));
        let pointer = offset + 1;
        self.placed.push((rows.to_vec(), pointer));
        pointer
    }
}

#[derive(Clone, Copy, Debug)]
struct Pointers {
    wave: u8,
    pulse: u8,
}

#[derive(Clone, Debug, Default)]
struct SoundTables {
    wave: Table,
    pulse: Table,
    pointers: BTreeMap<Sound, Pointers>,
}

impl SoundTables {
    fn new(voicings: &[Voicing]) -> Self {
        let mut tables = Self::default();
        for voicing in voicings {
            if tables.pointers.contains_key(&voicing.sound) {
                continue;
            }
            let timbre = voicing.sound.timbre();
            let pointers = Pointers {
                wave: tables.wave.place(&timbre.wave),
                pulse: tables.pulse.place(&timbre.pulse),
            };
            tables.pointers.insert(voicing.sound, pointers);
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
        let pointers = tables.pointers[&self.sound];
        let sustain = sustain_level(self.volume) << 4;
        let (attack_decay, sustain_release) = match self.sound.fade {
            Fade::Held => (TRIANGLE.attack_decay, sustain),
            Fade::In { attack } => (attack << 4, sustain),
            Fade::Out { release } => (TRIANGLE.attack_decay, sustain | release),
        };
        GoatInstrument {
            attack_decay,
            sustain_release,
            wave_pointer: pointers.wave,
            pulse_pointer: pointers.pulse,
            ..TRIANGLE
        }
    }
}

fn sustain_level(volume: u8) -> u8 {
    let loudest = MAX_VOLUME.unsigned_abs();
    let level = (LOUDEST_SUSTAIN * u32::from(volume) + loudest / 2) / loudest;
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
}

impl InstrumentTable {
    pub(super) fn new(uses: &VoicingUses) -> Self {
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
        let tables = SoundTables::new(&voicings);
        Self {
            voicings,
            folds,
            tables,
            substitutions: substitutions(uses),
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
        all.extend(losses);
        all
    }
}

fn substitutions(uses: &VoicingUses) -> Vec<C64Loss> {
    let mut first_notes: BTreeMap<Sound, SongPlace> = BTreeMap::new();
    for (voicing, used) in &uses.uses {
        let first = first_notes
            .entry(voicing.sound.held())
            .or_insert(used.first_note);
        if used.first_note.song_order() < first.song_order() {
            *first = used.first_note;
        }
    }
    let mut losses: Vec<C64Loss> = first_notes
        .into_iter()
        .filter_map(|(sound, first_note)| {
            sound
                .played_as()
                .map(|played_as| C64Loss::SubstitutedInstrument {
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
