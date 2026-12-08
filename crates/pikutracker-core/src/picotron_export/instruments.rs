use crate::picotron_cart::{INSTRUMENT_BYTES, MusicImage, PicotronInstrument, WAVETABLES_AT};
use crate::synth::FixedShape;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wavetable {
    Default,
    Noise,
    Exact,
}

impl Wavetable {
    const fn index(self) -> u8 {
        match self {
            Self::Default => 0,
            Self::Noise => 1,
            Self::Exact => 2,
        }
    }
}

const TABLE_SIZE_LOG2: u8 = 10;
const TABLE_SAMPLES: usize = 1 << TABLE_SIZE_LOG2;
const SAMPLE_BYTES: usize = 2;
const ONE_ENTRY: u8 = 0;
const PICOTRON_MUSIC_LOAD_ADDRESS: usize = 0x30000;

const fn exact_table_at(shape: FixedShape) -> usize {
    WAVETABLES_AT + shape as usize * TABLE_SAMPLES * SAMPLE_BYTES
}

fn single_cycle(shape: FixedShape) -> impl Iterator<Item = f32> {
    (0..TABLE_SAMPLES).map(move |index| shape.unbuzzed(index as f32 / TABLE_SAMPLES as f32))
}

const fn exact_table_descriptor(shape: FixedShape) -> [u8; 4] {
    let address = PICOTRON_MUSIC_LOAD_ADDRESS + exact_table_at(shape);
    [
        (address >> 8) as u8,
        (address >> 16) as u8,
        TABLE_SIZE_LOG2,
        ONE_ENTRY,
    ]
}

pub fn write_exact_wavetables(image: &mut MusicImage) {
    let loudest = FixedShape::ALL
        .into_iter()
        .flat_map(single_cycle)
        .fold(0.0_f32, |loudest, sample| loudest.max(sample.abs()));
    let scale = f32::from(i16::MAX) / loudest;
    for shape in FixedShape::ALL {
        let samples: Vec<i16> = single_cycle(shape)
            .map(|sample| (sample * scale).round() as i16)
            .collect();
        image.set_wavetable(exact_table_at(shape), &samples);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Detune {
    pub tenths_of_a_cent: i16,
}

impl Detune {
    pub const NONE: Self = Self {
        tenths_of_a_cent: 0,
    };

    fn bend_value(self) -> u8 {
        let tenths_per_bend_step = 1000.0 / f64::from(BEND_STEPS_PER_SEMITONE);
        (f64::from(self.tenths_of_a_cent) / tenths_per_bend_step).round() as i8 as u8
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Oscillator {
    pub wavetable: Wavetable,
    pub wave_position: u8,
    pub semitones: i8,
    pub detune: Detune,
    pub volume: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Filter {
    pub cutoff: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BuiltInInstrument {
    pub name: &'static str,
    pub oscillators: &'static [Oscillator],
    pub filter: Option<Filter>,
    pub exact_table: Option<FixedShape>,
}

pub const PROVISIONAL_NOISE_POSITION: u8 = 0;
pub const PROVISIONAL_NOISE_CUTOFF: u8 = 0x40;

const FULL_VOLUME: u8 = 0x30;
const HALF_VOLUME: u8 = FULL_VOLUME / 2;
const PHASER_DETUNE: Detune = Detune {
    tenths_of_a_cent: -136,
};

const EXACT: Oscillator = Oscillator {
    wavetable: Wavetable::Exact,
    wave_position: 0,
    semitones: 0,
    detune: Detune::NONE,
    volume: FULL_VOLUME,
};

const fn exact(name: &'static str, shape: FixedShape) -> BuiltInInstrument {
    BuiltInInstrument {
        name,
        oscillators: &[EXACT],
        filter: None,
        exact_table: Some(shape),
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
            wavetable: Wavetable::Noise,
            wave_position: PROVISIONAL_NOISE_POSITION,
            semitones: 0,
            detune: Detune::NONE,
            volume: FULL_VOLUME,
        }],
        filter: Some(Filter {
            cutoff: PROVISIONAL_NOISE_CUTOFF,
        }),
        exact_table: None,
    },
    BuiltInInstrument {
        name: "phaser",
        oscillators: &[
            EXACT,
            Oscillator {
                detune: PHASER_DETUNE,
                volume: HALF_VOLUME,
                ..EXACT
            },
        ],
        filter: None,
        exact_table: Some(FixedShape::Triangle),
    },
];

const NODE_BYTES: usize = 0x20;
const ROOT_NODE: usize = 0;
const FIRST_OSCILLATOR_NODE: usize = 1;
const PARENT_BYTE: usize = 0x00;
const KIND_BYTE: usize = 0x01;
const VOLUME_BYTE: usize = 0x05;
const TUNE_BYTE: usize = 0x0D;
const BEND_BYTE: usize = 0x11;
const WAVE_POSITION_BYTE: usize = 0x15;
const WAVETABLE_SHIFT: u8 = 4;
const CUTOFF_BYTE: usize = 0x11;
const OSCILLATOR_KIND: u8 = 0x02;
const FILTER_KIND: u8 = 0x08;
const BEND_STEPS_PER_SEMITONE: u16 = 0x100;

const PICOTRON_DEFAULT_ROOT_NODE: [u8; 0x14] = [
    0x00, 0x01, 0x00, 0x00, 0x06, 0x30, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00,
    0x01, 0x00, 0x00, 0x00,
];
const PICOTRON_DEFAULT_OSCILLATOR_NODE: [u8; 0x1C] = [
    0x00, 0x02, 0x00, 0x00, 0x02, 0x30, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x21, 0x00, 0x00, 0x00,
    0x01, 0x00, 0x00, 0x00, 0x00, 0x40, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];
const ENVELOPES_AT: usize = 0x100;
const PICOTRON_DEFAULT_ENVELOPE: [u8; 0x0B] = [
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x28, 0xFF,
];
const WAVETABLE_DESCRIPTORS_AT: usize = 0x1E0;
const PICOTRON_DEFAULT_WAVETABLE_DESCRIPTORS: [u8; 8] =
    [0x00, 0xF8, 0x0A, 0xFF, 0x80, 0xF7, 0x0D, 0x01];
const DESCRIPTOR_BYTES: usize = 4;

fn node(bytes: &mut [u8; INSTRUMENT_BYTES], index: usize) -> &mut [u8] {
    &mut bytes[index * NODE_BYTES..(index + 1) * NODE_BYTES]
}

fn write_oscillator(node: &mut [u8], parent: usize, oscillator: &Oscillator) {
    node[..PICOTRON_DEFAULT_OSCILLATOR_NODE.len()]
        .copy_from_slice(&PICOTRON_DEFAULT_OSCILLATOR_NODE);
    node[PARENT_BYTE] = parent as u8;
    node[VOLUME_BYTE] = oscillator.volume;
    node[TUNE_BYTE] = oscillator.semitones as u8;
    node[BEND_BYTE] = oscillator.detune.bend_value();
    node[WAVE_POSITION_BYTE] = oscillator.wave_position;
    node[KIND_BYTE] = OSCILLATOR_KIND | oscillator.wavetable.index() << WAVETABLE_SHIFT;
}

fn write_filter(node: &mut [u8], parent: usize, filter: Filter) {
    node[PARENT_BYTE] = parent as u8;
    node[KIND_BYTE] = FILTER_KIND;
    node[CUTOFF_BYTE] = filter.cutoff;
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
    if let Some(filter) = instrument.filter {
        let index = FIRST_OSCILLATOR_NODE + instrument.oscillators.len();
        write_filter(node(&mut bytes, index), FIRST_OSCILLATOR_NODE, filter);
    }
    bytes[ENVELOPES_AT..ENVELOPES_AT + PICOTRON_DEFAULT_ENVELOPE.len()]
        .copy_from_slice(&PICOTRON_DEFAULT_ENVELOPE);
    bytes[WAVETABLE_DESCRIPTORS_AT..WAVETABLE_DESCRIPTORS_AT + 8]
        .copy_from_slice(&PICOTRON_DEFAULT_WAVETABLE_DESCRIPTORS);
    if let Some(shape) = instrument.exact_table {
        let at =
            WAVETABLE_DESCRIPTORS_AT + usize::from(Wavetable::Exact.index()) * DESCRIPTOR_BYTES;
        bytes[at..at + DESCRIPTOR_BYTES].copy_from_slice(&exact_table_descriptor(shape));
    }
    let mut instrument_bytes = PicotronInstrument::new(bytes);
    instrument_bytes.set_name(instrument.name);
    instrument_bytes
}
