use crate::picotron_cart::{INSTRUMENT_BYTES, PicotronInstrument};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wavetable {
    Default,
    Noise,
}

impl Wavetable {
    const fn index(self) -> u8 {
        match self {
            Self::Default => 0,
            Self::Noise => 1,
        }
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
}

const PROVISIONAL_SHAPES: u16 = 5;
const WAVE_POSITIONS: u16 = 0x100;

const fn provisional_position(shape: u16) -> u8 {
    (shape * (WAVE_POSITIONS / PROVISIONAL_SHAPES)) as u8
}

pub const PROVISIONAL_TRIANGLE_POSITION: u8 = provisional_position(0);
pub const PROVISIONAL_TILTED_SAW_POSITION: u8 = provisional_position(1);
pub const PROVISIONAL_SAW_POSITION: u8 = provisional_position(2);
pub const PROVISIONAL_SQUARE_POSITION: u8 = provisional_position(3);
pub const PROVISIONAL_PULSE_POSITION: u8 = provisional_position(4);
pub const PROVISIONAL_NOISE_POSITION: u8 = 0;
pub const PROVISIONAL_NOISE_CUTOFF: u8 = 0x40;

const FULL_VOLUME: u8 = 0x30;
const HALF_VOLUME: u8 = FULL_VOLUME / 2;
const OCTAVE: i8 = 12;
const PHASER_DETUNE: Detune = Detune {
    tenths_of_a_cent: -136,
};

const fn on_default_wavetable(wave_position: u8) -> Oscillator {
    Oscillator {
        wavetable: Wavetable::Default,
        wave_position,
        semitones: 0,
        detune: Detune::NONE,
        volume: FULL_VOLUME,
    }
}

const TRIANGLE: Oscillator = on_default_wavetable(PROVISIONAL_TRIANGLE_POSITION);

const fn unfiltered(name: &'static str, oscillators: &'static [Oscillator]) -> BuiltInInstrument {
    BuiltInInstrument {
        name,
        oscillators,
        filter: None,
    }
}

pub(super) const TRIANGLE_INSTRUMENT: BuiltInInstrument = unfiltered("triangle", &[TRIANGLE]);

pub const BUILT_IN_INSTRUMENTS: [BuiltInInstrument; 8] = [
    TRIANGLE_INSTRUMENT,
    unfiltered(
        "tilted saw",
        &[on_default_wavetable(PROVISIONAL_TILTED_SAW_POSITION)],
    ),
    unfiltered("saw", &[on_default_wavetable(PROVISIONAL_SAW_POSITION)]),
    unfiltered(
        "square",
        &[on_default_wavetable(PROVISIONAL_SQUARE_POSITION)],
    ),
    unfiltered("pulse", &[on_default_wavetable(PROVISIONAL_PULSE_POSITION)]),
    unfiltered(
        "organ",
        &[
            TRIANGLE,
            Oscillator {
                semitones: OCTAVE,
                ..TRIANGLE
            },
        ],
    ),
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
    },
    unfiltered(
        "phaser",
        &[
            TRIANGLE,
            Oscillator {
                detune: PHASER_DETUNE,
                volume: HALF_VOLUME,
                ..TRIANGLE
            },
        ],
    ),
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
    let mut instrument_bytes = PicotronInstrument::new(bytes);
    instrument_bytes.set_name(instrument.name);
    instrument_bytes
}
