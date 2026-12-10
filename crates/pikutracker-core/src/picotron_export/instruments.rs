use super::losses::filter_names;
use super::translate::VOLUME_SCALE;
use crate::cart::{CartNote, SFX_NOTES, Sfx};
use crate::cart_import::filters_of;
use crate::picotron_cart::{
    INSTRUMENT_BYTES, MusicImage, PicotronEnvelope, PicotronInstrument, PicotronKnob,
    PicotronParameter, WAVETABLES_AT,
};
use crate::project::{MAX_VOLUME, SEMITONES_PER_OCTAVE};
use crate::synth::{
    FX_ARP_FAST, FX_ARP_SLOW, FX_DROP, FX_FADE_IN, FX_FADE_OUT, FX_SLIDE, FX_VIBRATO, FixedShape,
    INST_NOISE, INST_PHASER, MIDDLE_KEY, noise_loudness, smoothed_noise_samples,
};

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
const ONE_ENTRY: u8 = 0;
const PICOTRON_MUSIC_LOAD_ADDRESS: usize = 0x30000;
const SHAPE_SIZE_LOG2: u8 = 10;
const SHAPE_SAMPLES: usize = 1 << SHAPE_SIZE_LOG2;
const NOISE_SIZE_LOG2: u8 = 13;
const NOISE_SAMPLES: usize = 1 << NOISE_SIZE_LOG2;
const NOISE_OCTAVES_DOWN: i8 = 6;
const NOISE_TUNE: i8 = -NOISE_OCTAVES_DOWN * SEMITONES_PER_OCTAVE as i8;
const NOISE_NOTE_CYCLES_PER_TABLE_SAMPLE: f32 = 1.0 / 16.0;
const NOISE_LEVEL_KEY: i16 = 48;
const LOUDEST_VOLUME: u8 = 0x40;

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

    const fn descriptor(self, entries: u8) -> [u8; 4] {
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
pub struct BuiltInInstrument {
    pub name: &'static str,
    pub oscillators: &'static [Oscillator],
    pub table: ExactTable,
}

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
                detune: PHASER_DETUNE,
                volume: HALF_VOLUME,
                ..EXACT
            },
        ],
        table: ExactTable::Shape(FixedShape::Triangle),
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
const OSCILLATOR_KIND: u8 = 0x02;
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

fn write_exact_descriptor(bytes: &mut [u8; INSTRUMENT_BYTES], descriptor: [u8; DESCRIPTOR_BYTES]) {
    write_descriptor(bytes, Wavetable::Exact, descriptor);
}

fn write_descriptor(
    bytes: &mut [u8; INSTRUMENT_BYTES],
    wavetable: Wavetable,
    descriptor: [u8; DESCRIPTOR_BYTES],
) {
    let at = WAVETABLE_DESCRIPTORS_AT + usize::from(wavetable.index()) * DESCRIPTOR_BYTES;
    bytes[at..at + DESCRIPTOR_BYTES].copy_from_slice(&descriptor);
}

fn every_exact_shape_instrument() -> PicotronInstrument {
    let first = FixedShape::ALL[0];
    let mut bytes: [u8; INSTRUMENT_BYTES] = built_in_instrument(&exact("", first))
        .bytes()
        .try_into()
        .expect("an instrument is INSTRUMENT_BYTES long");
    write_exact_descriptor(
        &mut bytes,
        ExactTable::Shape(first).descriptor(FixedShape::ALL.len() as u8),
    );
    PicotronInstrument::new(bytes)
}

const TUNE_ENVELOPE: u8 = 1;
const VOL_ENVELOPE: u8 = 2;
const WAVE_ENVELOPE: u8 = 3;
const FADE_ENVELOPE: u8 = 4;
const NOISE_TUNE_ENVELOPE: u8 = 5;
const NOISE_VOL_ENVELOPE: u8 = 6;
const PHASER_VOL_ENVELOPE: u8 = 7;
const WAVE_ON_ENTRIES: [u8; 6] = [2, 45, 88, 130, 173, 216];
const FULL_WAVE_RANGE: (u8, u8) = (0x00, 0xFF);
const LONGEST_SPD_OF_ITS_OWN_TICKS: u8 = 16;
const LONGEST_HEARD_SPD: u8 = 64;
const FULL_TUNE_RANGE: (i8, i8) = (-128, 127);
const ENVELOPE_LEVELS: f32 = 255.0;
const SILENT_LEVEL: u8 = 0;
const FULL_LEVEL: u8 = u8::MAX;

fn stepped(envelope: u8, flags: u8, range: (u8, u8)) -> PicotronParameter {
    PicotronParameter {
        flags: flags | PicotronParameter::OBSERVES_ENVELOPE,
        value: range.1,
        range_start: range.0,
        envelope_index: envelope,
        scale: 0,
    }
}

fn tuned(envelope: u8) -> PicotronParameter {
    stepped(
        envelope,
        PicotronParameter::ADD | PicotronParameter::QUANTIZED,
        (FULL_TUNE_RANGE.0 as u8, FULL_TUNE_RANGE.1 as u8),
    )
}

fn gated(envelope: u8, full: u8) -> PicotronParameter {
    stepped(envelope, PicotronParameter::MULTIPLY, (0, full))
}

const NOISE_OSCILLATOR: Oscillator = Oscillator {
    wavetable: Wavetable::Noise,
    ..EXACT
};

const PHASER_OSCILLATORS: [Oscillator; 2] = [
    Oscillator {
        wavetable: Wavetable::Phaser,
        ..EXACT
    },
    Oscillator {
        wavetable: Wavetable::Phaser,
        detune: PHASER_DETUNE,
        volume: HALF_VOLUME,
        ..EXACT
    },
];

fn with_oscillators(
    instrument: &PicotronInstrument,
    oscillators: &[(usize, usize, Oscillator)],
    edit: impl FnOnce(&mut [u8; INSTRUMENT_BYTES]),
) -> PicotronInstrument {
    let mut bytes: [u8; INSTRUMENT_BYTES] = instrument
        .bytes()
        .try_into()
        .expect("an instrument is INSTRUMENT_BYTES long");
    for (index, parent, oscillator) in oscillators {
        write_oscillator(node(&mut bytes, *index), *parent, oscillator);
    }
    edit(&mut bytes);
    PicotronInstrument::new(bytes)
}

fn tune_level(note: CartNote) -> u8 {
    (i16::from(note.pitch) - MIDDLE_KEY - i16::from(FULL_TUNE_RANGE.0)) as u8
}

fn volume_level(note: CartNote) -> u8 {
    (f32::from(note.volume) * ENVELOPE_LEVELS / MAX_VOLUME as f32).round() as u8
}

fn noise_level(note: CartNote) -> u8 {
    let track_volume = noise_note_volume(note.volume * VOLUME_SCALE, note.pitch);
    let full_step = MAX_VOLUME as f32 * f32::from(VOLUME_SCALE);
    let oscillator_volume = f32::from(track_volume) / full_step * f32::from(FULL_VOLUME);
    (oscillator_volume / f32::from(LOUDEST_VOLUME) * ENVELOPE_LEVELS).round() as u8
}

fn noise_tune_level(note: CartNote) -> u8 {
    tune_level(note).wrapping_add_signed(NOISE_TUNE)
}

fn only_on(wanted: Voice, level: fn(CartNote) -> u8) -> impl Fn(CartNote) -> u8 {
    move |note| {
        if note.volume > 0 && voice(note) == wanted {
            level(note)
        } else {
            0
        }
    }
}

fn is_carried(effect: u8) -> bool {
    matches!(effect, 0 | FX_FADE_IN | FX_FADE_OUT)
}

const EFFECT_NAMES: [(u8, &str); 7] = [
    (FX_SLIDE, "SLIDE"),
    (FX_VIBRATO, "VIBRATO"),
    (FX_DROP, "DROP"),
    (FX_FADE_IN, "FADE IN"),
    (FX_FADE_OUT, "FADE OUT"),
    (FX_ARP_FAST, "ARP FAST"),
    (FX_ARP_SLOW, "ARP SLOW"),
];
const NOTES_PAST_WHAT_FITS: &str = "NOTES PAST 16";
const SPEED_PART: &str = "SPEED";

fn step_ticks(spd: u8) -> u16 {
    let spd = u16::from(spd);
    match spd {
        0..=16 => spd,
        17..=32 => 2 * spd - 16,
        _ => 4 * spd - 80,
    }
}

fn envelope_speed(speed: u8) -> (u8, bool) {
    if speed <= LONGEST_SPD_OF_ITS_OWN_TICKS {
        return (speed.max(1), true);
    }
    let spd = (LONGEST_SPD_OF_ITS_OWN_TICKS..=LONGEST_HEARD_SPD)
        .min_by_key(|&spd| step_ticks(spd).abs_diff(u16::from(speed)))
        .unwrap_or(LONGEST_HEARD_SPD);
    (spd, step_ticks(spd) == u16::from(speed))
}

fn without_dropped_effect(note: CartNote) -> CartNote {
    if is_carried(note.effect) {
        note
    } else {
        CartNote { effect: 0, ..note }
    }
}

fn fade_levels(effect: u8) -> (u8, u8) {
    match effect {
        FX_FADE_IN => (SILENT_LEVEL, FULL_LEVEL),
        FX_FADE_OUT => (FULL_LEVEL, SILENT_LEVEL),
        _ => (FULL_LEVEL, FULL_LEVEL),
    }
}

fn is_fade(note: CartNote) -> bool {
    note.volume > 0 && matches!(note.effect, FX_FADE_IN | FX_FADE_OUT)
}

struct Demand {
    index: usize,
    level: u8,
    note: usize,
}

fn demands(notes: &[CartNote], loop_points: Option<(u8, u8)>) -> Vec<Demand> {
    notes
        .iter()
        .enumerate()
        .filter(|(_, note)| note.volume > 0)
        .flat_map(|(index, note)| {
            let next = match loop_points {
                Some((start, end)) if index + 1 == usize::from(end) => usize::from(start),
                _ => index + 1,
            };
            let (start, end) = fade_levels(note.effect);
            [(index, start), (next, end)].map(|(at, level)| Demand {
                index: at,
                level,
                note: index,
            })
        })
        .collect()
}

fn written_fades(
    notes: &mut [CartNote],
    loop_points: Option<(u8, u8)>,
) -> Option<[u8; PicotronEnvelope::VALUES]> {
    let asked = demands(notes, loop_points);
    for demand in asked.iter().filter(|demand| demand.level == SILENT_LEVEL) {
        if asked
            .iter()
            .any(|other| other.index == demand.index && other.level != SILENT_LEVEL)
        {
            notes[demand.note].effect = 0;
        }
    }
    if !notes.iter().any(|&note| is_fade(note)) {
        return None;
    }
    let asked = demands(notes, loop_points);
    if asked
        .iter()
        .any(|demand| demand.index == PicotronEnvelope::VALUES)
    {
        for note in notes.iter_mut().filter(|note| is_fade(**note)) {
            note.effect = 0;
        }
        return None;
    }
    Some(std::array::from_fn(|index| {
        asked
            .iter()
            .find(|demand| demand.index == index)
            .map_or(SILENT_LEVEL, |demand| demand.level)
    }))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Voice {
    Shape(FixedShape),
    Noise,
    Phaser,
}

fn voice(note: CartNote) -> Voice {
    match note.instrument {
        INST_NOISE => Voice::Noise,
        INST_PHASER => Voice::Phaser,
        instrument => Voice::Shape(FixedShape::ALL[usize::from(instrument)]),
    }
}

fn exact_shape(note: CartNote) -> Option<FixedShape> {
    match voice(note) {
        Voice::Shape(shape) => Some(shape),
        Voice::Noise | Voice::Phaser => None,
    }
}

fn wave_level(note: CartNote) -> u8 {
    exact_shape(note).map_or(0, |shape| WAVE_ON_ENTRIES[shape as usize])
}

enum Shapes {
    One(FixedShape),
    Several,
}

struct Voices {
    shapes: Shapes,
    noise: bool,
    phaser: bool,
}

fn voices(audible: &[CartNote]) -> Voices {
    let voices: Vec<Voice> = audible.iter().map(|&note| voice(note)).collect();
    let mut shapes = voices.iter().filter_map(|voice| match voice {
        Voice::Shape(shape) => Some(*shape),
        Voice::Noise | Voice::Phaser => None,
    });
    let first = shapes.next().unwrap_or(FixedShape::Triangle);
    let shapes = if shapes.all(|shape| shape == first) {
        Shapes::One(first)
    } else {
        Shapes::Several
    };
    Voices {
        shapes,
        noise: voices.contains(&Voice::Noise),
        phaser: voices.contains(&Voice::Phaser),
    }
}

pub struct RebuiltSfxInstrument {
    pub instrument: PicotronInstrument,
    pub lost: Vec<&'static str>,
}

fn lost_parts(
    sfx: Sfx<'_>,
    kept: &[CartNote],
    carried: &[CartNote],
    exact_speed: bool,
    cut: bool,
) -> Vec<&'static str> {
    let effects = EFFECT_NAMES.into_iter().filter_map(|(effect, name)| {
        kept.iter()
            .zip(carried)
            .any(|(kept, carried)| {
                kept.volume > 0 && kept.effect == effect && carried.effect != effect
            })
            .then_some(name)
    });
    effects
        .chain(filter_names(filters_of(sfx)))
        .chain((!exact_speed).then_some(SPEED_PART))
        .chain(cut.then_some(NOTES_PAST_WHAT_FITS))
        .collect()
}

pub fn rebuilt_sfx_instrument(sfx: Sfx<'_>) -> Option<RebuiltSfxInstrument> {
    if sfx.is_waveform_instrument() {
        return None;
    }
    let (spd, exact_speed) = envelope_speed(sfx.speed());
    let notes: Vec<CartNote> = (0..SFX_NOTES).map(|index| sfx.note(index)).collect();
    let fits = PicotronEnvelope::VALUES as u8;
    let loops = sfx.loop_start() < sfx.loop_end();
    let played = if loops {
        usize::from(sfx.loop_end())
    } else {
        notes
            .iter()
            .rposition(|note| note.volume > 0)
            .map_or(0, |last| last + 1)
    };
    let cut = played > PicotronEnvelope::VALUES;
    let kept = &notes[..played.min(PicotronEnvelope::VALUES)];
    let mut notes: Vec<CartNote> = kept
        .iter()
        .map(|&note| without_dropped_effect(note))
        .collect();
    let loop_points =
        (loops && sfx.loop_start() < fits).then(|| (sfx.loop_start(), sfx.loop_end().min(fits)));
    let fades = written_fades(&mut notes, loop_points);
    let lost = lost_parts(sfx, kept, &notes, exact_speed, cut);
    let audible: Vec<CartNote> = notes
        .iter()
        .copied()
        .filter(|note| note.volume > 0)
        .collect();
    let voices = voices(&audible);
    let levels = |level: &dyn Fn(CartNote) -> u8| {
        std::array::from_fn(|index| notes.get(index).map_or(0, |&note| level(note)))
    };
    let envelope = |values| {
        let mut envelope = PicotronEnvelope::data(values, spd);
        if let Some((start, end)) = loop_points {
            envelope.loop_start = start;
            envelope.loop_end = end;
        }
        envelope
    };
    let mut instrument = match voices.shapes {
        Shapes::One(shape) => built_in_instrument(&exact("", shape)),
        Shapes::Several => {
            let mut instrument = every_exact_shape_instrument();
            instrument.set_parameter(
                FIRST_OSCILLATOR_NODE,
                PicotronKnob::Wave,
                stepped(WAVE_ENVELOPE, 0, FULL_WAVE_RANGE),
            );
            instrument.set_envelope(usize::from(WAVE_ENVELOPE), &envelope(levels(&wave_level)));
            instrument
        }
    };
    instrument.set_parameter(
        FIRST_OSCILLATOR_NODE,
        PicotronKnob::Tune,
        tuned(TUNE_ENVELOPE),
    );
    instrument.set_envelope(usize::from(TUNE_ENVELOPE), &envelope(levels(&tune_level)));
    let shape_volume = |note: CartNote| {
        if exact_shape(note).is_some() {
            volume_level(note)
        } else {
            0
        }
    };
    instrument.set_parameter(
        FIRST_OSCILLATOR_NODE,
        PicotronKnob::Vol,
        gated(VOL_ENVELOPE, FULL_VOLUME),
    );
    instrument.set_envelope(usize::from(VOL_ENVELOPE), &envelope(levels(&shape_volume)));
    let mut next_node = FIRST_OSCILLATOR_NODE + 1;
    if voices.noise {
        let node = next_node;
        next_node += 1;
        instrument = with_oscillators(
            &instrument,
            &[(node, ROOT_NODE, NOISE_OSCILLATOR)],
            |bytes| {
                write_descriptor(
                    bytes,
                    Wavetable::Noise,
                    ExactTable::Noise.descriptor(ONE_ENTRY),
                );
            },
        );
        instrument.set_parameter(node, PicotronKnob::Tune, tuned(NOISE_TUNE_ENVELOPE));
        instrument.set_envelope(
            usize::from(NOISE_TUNE_ENVELOPE),
            &envelope(levels(&only_on(Voice::Noise, noise_tune_level))),
        );
        instrument.set_parameter(
            node,
            PicotronKnob::Vol,
            gated(NOISE_VOL_ENVELOPE, LOUDEST_VOLUME),
        );
        instrument.set_envelope(
            usize::from(NOISE_VOL_ENVELOPE),
            &envelope(levels(&only_on(Voice::Noise, noise_level))),
        );
    }
    if voices.phaser {
        let node = next_node;
        let [first, second] = PHASER_OSCILLATORS;
        instrument = with_oscillators(
            &instrument,
            &[(node, ROOT_NODE, first), (node + 1, node, second)],
            |bytes| {
                write_descriptor(
                    bytes,
                    Wavetable::Phaser,
                    ExactTable::Shape(FixedShape::Triangle).descriptor(ONE_ENTRY),
                );
            },
        );
        instrument.set_parameter(node, PicotronKnob::Tune, tuned(TUNE_ENVELOPE));
        instrument.set_parameter(
            node,
            PicotronKnob::Vol,
            gated(PHASER_VOL_ENVELOPE, FULL_VOLUME),
        );
        instrument.set_envelope(
            usize::from(PHASER_VOL_ENVELOPE),
            &envelope(levels(&only_on(Voice::Phaser, volume_level))),
        );
    }
    if let Some(fades) = fades {
        instrument.set_parameter(
            ROOT_NODE,
            PicotronKnob::Vol,
            gated(FADE_ENVELOPE, FULL_VOLUME),
        );
        instrument.set_envelope(
            usize::from(FADE_ENVELOPE),
            &PicotronEnvelope {
                flags: PicotronEnvelope::LERP,
                ..envelope(fades)
            },
        );
    }
    Some(RebuiltSfxInstrument { instrument, lost })
}
