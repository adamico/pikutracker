use super::lua::{Lua, plain_data_file};
use crate::synth::INST_TRIANGLE;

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

fn definition(instrument: u8) -> &'static BuiltInDefinition {
    BUILT_IN_DEFINITIONS
        .get(usize::from(instrument))
        .unwrap_or(&BUILT_IN_DEFINITIONS[usize::from(INST_TRIANGLE)])
}

pub(super) fn key(instrument: u8) -> &'static str {
    definition(instrument).key
}

pub(super) fn instrument_file(instrument: u8) -> String {
    let definition = definition(instrument);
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
