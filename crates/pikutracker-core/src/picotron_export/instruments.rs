use crate::picotron_cart::{
    ENVELOPES_AT, INSTRUMENT_BYTES, MusicImage, NODE_BYTES, PicotronInstrument, WAVETABLES_AT,
};
use crate::project::SEMITONES_PER_OCTAVE;
use crate::synth::{FixedShape, PHASER_SECOND_WAVE, noise_loudness, smoothed_noise_samples};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wavetable {
    Default,
    Noise,
    Exact,
    Phaser,
}

impl Wavetable {
    const fn index(self) -> u8 {
        match self {
            Self::Default => 0,
            Self::Noise => 1,
            Self::Exact => 2,
            Self::Phaser => 3,
        }
    }
}

const SAMPLE_BYTES: usize = 2;
pub(super) const ONE_ENTRY: u8 = 0;
const PICOTRON_MUSIC_LOAD_ADDRESS: usize = 0x30000;
const SHAPE_SIZE_LOG2: u8 = 10;
const SHAPE_SAMPLES: usize = 1 << SHAPE_SIZE_LOG2;
const NOISE_SIZE_LOG2: u8 = 13;
const NOISE_SAMPLES: usize = 1 << NOISE_SIZE_LOG2;
const NOISE_OCTAVES_DOWN: i8 = 6;
pub(super) const NOISE_TUNE: i8 = -NOISE_OCTAVES_DOWN * SEMITONES_PER_OCTAVE as i8;
const NOISE_NOTE_CYCLES_PER_TABLE_SAMPLE: f32 = 1.0 / 16.0;
const NOISE_LEVEL_KEY: i16 = 48;
pub(super) const LOUDEST_VOLUME: u8 = 0x40;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExactTable {
    Shape(FixedShape),
    Noise,
}

impl ExactTable {
    const fn at(self) -> usize {
        let shape_index = match self {
            Self::Shape(shape) => shape as usize,
            Self::Noise => FixedShape::ALL.len(),
        };
        WAVETABLES_AT + shape_index * SHAPE_SAMPLES * SAMPLE_BYTES
    }

    const fn size_log2(self) -> u8 {
        match self {
            Self::Shape(_) => SHAPE_SIZE_LOG2,
            Self::Noise => NOISE_SIZE_LOG2,
        }
    }

    pub(super) const fn descriptor(self, entries: u8) -> [u8; 4] {
        let address = PICOTRON_MUSIC_LOAD_ADDRESS + self.at();
        [
            (address >> 8) as u8,
            (address >> 16) as u8,
            self.size_log2(),
            entries,
        ]
    }
}

fn single_cycle(shape: FixedShape) -> impl Iterator<Item = f32> {
    (0..SHAPE_SAMPLES).map(move |index| shape.unbuzzed(index as f32 / SHAPE_SAMPLES as f32))
}

const CLIPPED_LEVEL_STEPS: usize = 8;

fn rms(samples: &[f32]) -> f32 {
    let squares: f32 = samples.iter().map(|sample| sample * sample).sum();
    (squares / samples.len() as f32).sqrt()
}

fn clipped(samples: &[f32], gain: f32) -> Vec<f32> {
    let full_scale = f32::from(i16::MAX);
    samples
        .iter()
        .map(|sample| (sample * gain).round().clamp(-full_scale, full_scale))
        .collect()
}

fn noise_table(scale: f32) -> Vec<i16> {
    let samples = smoothed_noise_samples(NOISE_SAMPLES, NOISE_NOTE_CYCLES_PER_TABLE_SAMPLE);
    let target = noise_loudness(NOISE_LEVEL_KEY) * scale;
    let mut gain = target / rms(&samples);
    for _ in 0..CLIPPED_LEVEL_STEPS {
        gain *= target / rms(&clipped(&samples, gain));
    }
    clipped(&samples, gain)
        .into_iter()
        .map(|sample| sample as i16)
        .collect()
}

fn shape_table(shape: FixedShape, scale: f32) -> Vec<i16> {
    single_cycle(shape)
        .map(|sample| (sample * scale).round() as i16)
        .collect()
}

pub fn write_exact_wavetables(image: &mut MusicImage) {
    let loudest = FixedShape::ALL
        .into_iter()
        .flat_map(single_cycle)
        .fold(0.0_f32, |loudest, sample| loudest.max(sample.abs()));
    let scale = f32::from(i16::MAX) / loudest;
    for shape in FixedShape::ALL {
        let table = ExactTable::Shape(shape);
        image.set_wavetable(table.at(), &shape_table(shape, scale));
    }
    image.set_wavetable(ExactTable::Noise.at(), &noise_table(scale));
}

pub fn noise_note_volume(volume: u8, key: u8) -> u8 {
    let level = noise_loudness(i16::from(key)) / noise_loudness(NOISE_LEVEL_KEY);
    (f32::from(volume) * level)
        .round()
        .min(f32::from(LOUDEST_VOLUME)) as u8
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bend {
    pub numerator: u32,
    pub denominator: u32,
}

impl Bend {
    pub const NONE: Self = Self::of((1, 1));

    pub const fn of((numerator, denominator): (u32, u32)) -> Self {
        Self {
            numerator,
            denominator,
        }
    }

    fn value(self) -> u8 {
        let ratio = f64::from(self.numerator) / f64::from(self.denominator);
        let semitones = f64::from(SEMITONES_PER_OCTAVE) * ratio.log2();
        (semitones * f64::from(BEND_STEPS_PER_SEMITONE)).round() as i8 as u8
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Oscillator {
    pub wavetable: Wavetable,
    pub wave_position: u8,
    pub semitones: i8,
    pub bend: Bend,
    pub volume: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BuiltInInstrument {
    pub name: &'static str,
    pub oscillators: &'static [Oscillator],
    pub table: ExactTable,
}

pub(super) const FULL_VOLUME: u8 = 0x30;
pub(super) const HALF_OF_PARENT_VOLUME: u8 = LOUDEST_VOLUME / 2;
pub(super) const PHASER_BEND: Bend = Bend::of(PHASER_SECOND_WAVE);

pub(super) const EXACT: Oscillator = Oscillator {
    wavetable: Wavetable::Exact,
    wave_position: 0,
    semitones: 0,
    bend: Bend::NONE,
    volume: FULL_VOLUME,
};

pub(super) const fn exact(name: &'static str, shape: FixedShape) -> BuiltInInstrument {
    BuiltInInstrument {
        name,
        oscillators: &[EXACT],
        table: ExactTable::Shape(shape),
    }
}

pub(super) const TRIANGLE_INSTRUMENT: BuiltInInstrument = exact("triangle", FixedShape::Triangle);

pub const BUILT_IN_INSTRUMENTS: [BuiltInInstrument; 8] = [
    TRIANGLE_INSTRUMENT,
    exact("tilted saw", FixedShape::TiltedSaw),
    exact("saw", FixedShape::Saw),
    exact("square", FixedShape::Square),
    exact("pulse", FixedShape::Pulse),
    exact("organ", FixedShape::Organ),
    BuiltInInstrument {
        name: "noise",
        oscillators: &[Oscillator {
            semitones: NOISE_TUNE,
            ..EXACT
        }],
        table: ExactTable::Noise,
    },
    BuiltInInstrument {
        name: "phaser",
        oscillators: &[
            EXACT,
            Oscillator {
                bend: PHASER_BEND,
                volume: HALF_OF_PARENT_VOLUME,
                ..EXACT
            },
        ],
        table: ExactTable::Shape(FixedShape::Triangle),
    },
];

pub(super) const ROOT_NODE: usize = 0;
pub(super) const FIRST_OSCILLATOR_NODE: usize = 1;
const PARENT_BYTE: usize = 0x00;
const KIND_BYTE: usize = 0x01;
const VOLUME_BYTE: usize = 0x05;
const TUNE_BYTE: usize = 0x0D;
const BEND_BYTE: usize = 0x11;
const WAVE_POSITION_BYTE: usize = 0x15;
const WAVETABLE_SHIFT: u8 = 4;
const OSCILLATOR_KIND: u8 = 0x02;
const BEND_STEPS_PER_SEMITONE: u16 = 248;

const PICOTRON_DEFAULT_ROOT_NODE: [u8; 0x14] = [
    0x00, 0x01, 0x00, 0x00, 0x06, 0x30, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00,
    0x01, 0x00, 0x00, 0x00,
];
const PICOTRON_DEFAULT_OSCILLATOR_NODE: [u8; 0x1C] = [
    0x00, 0x02, 0x00, 0x00, 0x02, 0x30, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x21, 0x00, 0x00, 0x00,
    0x01, 0x00, 0x00, 0x00, 0x00, 0x40, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];
const PICOTRON_DEFAULT_ENVELOPE: [u8; 0x0B] = [
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x28, 0xFF,
];
const WAVETABLE_DESCRIPTORS_AT: usize = 0x1E0;
const PICOTRON_DEFAULT_WAVETABLE_DESCRIPTORS: [u8; 8] =
    [0x00, 0xF8, 0x0A, 0xFF, 0x80, 0xF7, 0x0D, 0x01];
const DESCRIPTOR_BYTES: usize = 4;

pub(super) fn node(bytes: &mut [u8; INSTRUMENT_BYTES], index: usize) -> &mut [u8] {
    &mut bytes[index * NODE_BYTES..(index + 1) * NODE_BYTES]
}

pub(super) fn write_oscillator(node: &mut [u8], parent: usize, oscillator: &Oscillator) {
    node[..PICOTRON_DEFAULT_OSCILLATOR_NODE.len()]
        .copy_from_slice(&PICOTRON_DEFAULT_OSCILLATOR_NODE);
    node[PARENT_BYTE] = parent as u8;
    node[VOLUME_BYTE] = oscillator.volume;
    node[TUNE_BYTE] = oscillator.semitones as u8;
    node[BEND_BYTE] = oscillator.bend.value();
    node[WAVE_POSITION_BYTE] = oscillator.wave_position;
    node[KIND_BYTE] = OSCILLATOR_KIND | oscillator.wavetable.index() << WAVETABLE_SHIFT;
}

pub fn built_in_instrument(instrument: &BuiltInInstrument) -> PicotronInstrument {
    let mut bytes = [0; INSTRUMENT_BYTES];
    node(&mut bytes, ROOT_NODE)[..PICOTRON_DEFAULT_ROOT_NODE.len()]
        .copy_from_slice(&PICOTRON_DEFAULT_ROOT_NODE);
    for (index, oscillator) in instrument.oscillators.iter().enumerate() {
        let parent = if index == 0 {
            ROOT_NODE
        } else {
            FIRST_OSCILLATOR_NODE
        };
        write_oscillator(
            node(&mut bytes, FIRST_OSCILLATOR_NODE + index),
            parent,
            oscillator,
        );
    }
    bytes[ENVELOPES_AT..ENVELOPES_AT + PICOTRON_DEFAULT_ENVELOPE.len()]
        .copy_from_slice(&PICOTRON_DEFAULT_ENVELOPE);
    bytes[WAVETABLE_DESCRIPTORS_AT..WAVETABLE_DESCRIPTORS_AT + 8]
        .copy_from_slice(&PICOTRON_DEFAULT_WAVETABLE_DESCRIPTORS);
    write_exact_descriptor(&mut bytes, instrument.table.descriptor(ONE_ENTRY));
    let mut instrument_bytes = PicotronInstrument::new(bytes);
    instrument_bytes.set_name(instrument.name);
    instrument_bytes
}

pub(super) fn write_exact_descriptor(
    bytes: &mut [u8; INSTRUMENT_BYTES],
    descriptor: [u8; DESCRIPTOR_BYTES],
) {
    write_descriptor(bytes, Wavetable::Exact, descriptor);
}

pub(super) fn write_descriptor(
    bytes: &mut [u8; INSTRUMENT_BYTES],
    wavetable: Wavetable,
    descriptor: [u8; DESCRIPTOR_BYTES],
) {
    let at = WAVETABLE_DESCRIPTORS_AT + usize::from(wavetable.index()) * DESCRIPTOR_BYTES;
    bytes[at..at + DESCRIPTOR_BYTES].copy_from_slice(&descriptor);
}
