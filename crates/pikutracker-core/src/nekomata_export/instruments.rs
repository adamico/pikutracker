use super::lua::{Lua, plain_data_file};
use super::names::file_prefix;
use crate::project::{
    CustomInstrument, FIRST_CUSTOM_INSTRUMENT, InstrumentSound, Project, SfxInstrument,
    WAVEFORM_SAMPLES, WaveformInstrument, slot_of_custom_instrument,
};
use crate::synth::{FixedShape, INST_TRIANGLE};

const HEADER: &str =
    "Instrument file written by pikutracker's Nekomata Export, and kept once it exists.";
const VOLUME: f64 = 0.5;
const HELD_ENVELOPE: [(&str, f64); 4] = [
    ("attack", 2.0),
    ("decay", 10.0),
    ("sustain", 1.0),
    ("release", 30.0),
];

struct BuiltInDefinition {
    key: &'static str,
    model: &'static str,
    controls: &'static [(&'static str, f64)],
}

const BUILT_IN_DEFINITIONS: [BuiltInDefinition; 8] = [
    BuiltInDefinition {
        key: "triangle",
        model: "VA",
        controls: &[("timbre", 0.0), ("morph", 0.0), ("aux", 1.0), ("amp", 1.76)],
    },
    BuiltInDefinition {
        key: "tilted_saw",
        model: "VA",
        controls: &[("timbre", 0.0), ("morph", 0.24), ("amp", 2.4)],
    },
    BuiltInDefinition {
        key: "saw",
        model: "VA",
        controls: &[("timbre", 0.0), ("morph", 0.48), ("amp", 3.0)],
    },
    BuiltInDefinition {
        key: "square",
        model: "VA",
        controls: &[("timbre", 0.5), ("morph", 1.0), ("amp", 4.1)],
    },
    BuiltInDefinition {
        key: "pulse",
        model: "VA",
        controls: &[("timbre", 0.36), ("morph", 1.0), ("amp", 4.1)],
    },
    BuiltInDefinition {
        key: "organ",
        model: "ADDITIVE",
        controls: &[("amp", 1.0)],
    },
    BuiltInDefinition {
        key: "noise",
        model: "PARTICLE",
        controls: &[
            ("harmonics", 0.0),
            ("timbre", 1.0),
            ("pin", 20000.0),
            ("amp", 3.0),
        ],
    },
    BuiltInDefinition {
        key: "phaser",
        model: "PHASE_DISTORTION",
        controls: &[("amp", 1.0)],
    },
];

const CUSTOM_KEYS: [&str; 8] = [
    "inst8", "inst9", "insta", "instb", "instc", "instd", "inste", "instf",
];

fn definition(built_in: u8) -> &'static BuiltInDefinition {
    BUILT_IN_DEFINITIONS
        .get(usize::from(built_in))
        .unwrap_or(&BUILT_IN_DEFINITIONS[usize::from(INST_TRIANGLE)])
}

pub(super) fn key(instrument: u8) -> &'static str {
    slot_of_custom_instrument(instrument).map_or_else(
        || definition(instrument).key,
        |slot| CUSTOM_KEYS[usize::from(slot)],
    )
}

pub(super) fn file_key(project: &Project, instrument: u8) -> String {
    let name = project
        .custom_instrument(instrument)
        .and_then(|custom| custom.name.as_deref())
        .filter(|_| is_custom(instrument));
    match name {
        Some(name) => format!("{}_{}", key(instrument), file_prefix(name)),
        None => key(instrument).to_owned(),
    }
}

pub(super) const fn is_custom(instrument: u8) -> bool {
    slot_of_custom_instrument(instrument).is_some()
}

pub(super) fn stand_in(project: &Project, instrument: u8) -> u8 {
    match project.custom_instrument(instrument) {
        Some(CustomInstrument {
            sound: InstrumentSound::Waveform(wave),
            ..
        }) => nearest_shape(wave),
        Some(CustomInstrument {
            sound: InstrumentSound::Sfx(sfx),
            ..
        }) => first_note_instrument(sfx),
        None => INST_TRIANGLE,
    }
}

pub(super) fn built_in_of(project: &Project, instrument: u8) -> u8 {
    if is_custom(instrument) {
        stand_in(project, instrument)
    } else {
        instrument
    }
}

fn first_note_instrument(sfx: &SfxInstrument) -> u8 {
    sfx.steps
        .iter()
        .find(|step| !step.is_silent())
        .map(|step| step.instrument())
        .filter(|&instrument| instrument < FIRST_CUSTOM_INSTRUMENT)
        .unwrap_or(INST_TRIANGLE)
}

fn centred(values: impl Iterator<Item = f64>) -> Vec<f64> {
    let values: Vec<f64> = values.collect();
    let mean = values.iter().sum::<f64>() / values.len() as f64;
    values.into_iter().map(|value| value - mean).collect()
}

fn likeness(wave: &[f64], shape: &[f64]) -> f64 {
    let size = |values: &[f64]| values.iter().map(|value| value * value).sum::<f64>().sqrt();
    let sizes = size(wave) * size(shape);
    if sizes == 0.0 {
        return 0.0;
    }
    (0..shape.len())
        .map(|shift| {
            wave.iter()
                .enumerate()
                .map(|(index, value)| value * shape[(index + shift) % shape.len()])
                .sum::<f64>()
        })
        .fold(f64::NEG_INFINITY, f64::max)
        / sizes
}

fn nearest_shape(wave: &WaveformInstrument) -> u8 {
    let samples = centred(wave.samples.iter().map(|&sample| f64::from(sample)));
    let mut nearest = (INST_TRIANGLE, 0.0);
    for (built_in, shape) in (0..).zip(FixedShape::ALL) {
        let cycle = centred(
            (0..WAVEFORM_SAMPLES)
                .map(|index| f64::from(shape.unbuzzed(index as f32 / WAVEFORM_SAMPLES as f32))),
        );
        let likeness = likeness(&samples, &cycle);
        if likeness > nearest.1 {
            nearest = (built_in, likeness);
        }
    }
    nearest.0
}

pub(super) fn instrument_file(project: &Project, instrument: u8) -> String {
    let definition = definition(built_in_of(project, instrument));
    let fields = [("model", Lua::Synth(definition.model))]
        .into_iter()
        .chain(
            definition
                .controls
                .iter()
                .map(|&(control, value)| (control, Lua::Number(value))),
        )
        .chain([
            ("volume", Lua::Number(VOLUME)),
            ("shape", Lua::Synth("ADSR")),
        ])
        .chain(
            HELD_ENVELOPE
                .iter()
                .map(|&(stage, value)| (stage, Lua::Number(value))),
        );
    plain_data_file(HEADER, &Lua::fields(fields))
}
