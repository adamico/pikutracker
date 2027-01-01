use super::filtered_instrument::FilteredInstrument;
use super::lua::{Lua, plain_data_file};
use super::names::{file_prefix, sample_name};
use crate::project::{
    CustomInstrument, InstrumentSound, Project, SfxInstrument, WAVEFORM_SAMPLES,
    WaveformInstrument, slot_of_custom_instrument,
};
use crate::synth::{FixedShape, INST_NOISE, INST_TRIANGLE};

const HEADER: &str =
    "Instrument file written by pikutracker's Nekomata Export, and kept once it exists.";
const SYNTH_LEVEL: f64 = 1.0;
const SAMPLE_ENVELOPE: [(&str, f64); 4] = [
    ("attack", 3.0),
    ("decay", 1.0),
    ("sustain", 1.0),
    ("release", 3.0),
];
const DAMPEN_1_CUTOFF: f64 = 0.82;
const DAMPEN_2_CUTOFF: f64 = 0.69;
const NOISE_MODEL: &str = "PARTICLE";
const NOISE_CONTROLS: [(&str, f64); 5] = [
    ("harmonics", 0.0),
    ("timbre", 1.0),
    ("pin", 20000.0),
    ("amp", 3.0),
    ("volume", 0.5),
];
const NOISE_ENVELOPE: [(&str, f64); 4] = [
    ("attack", 2.0),
    ("decay", 10.0),
    ("sustain", 1.0),
    ("release", 30.0),
];

const BUILT_IN_KEYS: [&str; 8] = [
    "triangle",
    "tilted_saw",
    "saw",
    "square",
    "pulse",
    "organ",
    "noise",
    "phaser",
];

const CUSTOM_KEYS: [&str; 8] = [
    "inst8", "inst9", "insta", "instb", "instc", "instd", "inste", "instf",
];

fn unfiltered_key(instrument: u8) -> &'static str {
    slot_of_custom_instrument(instrument).map_or_else(
        || BUILT_IN_KEYS[usize::from(instrument)],
        |slot| CUSTOM_KEYS[usize::from(slot)],
    )
}

pub(super) fn key(played: FilteredInstrument) -> String {
    played.named_after(unfiltered_key(played.instrument()))
}

pub(super) fn file_key(project: &Project, played: FilteredInstrument) -> String {
    let instrument = played.instrument();
    match project
        .custom_instrument_name(instrument)
        .filter(|_| is_custom(instrument))
    {
        Some(name) => played.named_after(&format!(
            "{}_{}",
            unfiltered_key(instrument),
            file_prefix(name)
        )),
        None => key(played),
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

fn built_in_of(project: &Project, played: FilteredInstrument) -> FilteredInstrument {
    if is_custom(played.instrument()) {
        FilteredInstrument::unfiltered(stand_in(project, played.instrument()))
    } else {
        played.undampened()
    }
}

fn first_note_instrument(sfx: &SfxInstrument) -> u8 {
    sfx.steps
        .iter()
        .find(|step| !step.is_silent())
        .map(|step| step.instrument())
        .filter(|&instrument| !is_custom(instrument))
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

pub(super) fn sampled_built_in(
    project: &Project,
    played: FilteredInstrument,
) -> Option<FilteredInstrument> {
    Some(built_in_of(project, played)).filter(|built_in| built_in.instrument() != INST_NOISE)
}

fn numbers<'a>(
    values: &'a [(&'static str, f64)],
) -> impl Iterator<Item = (&'static str, Lua)> + 'a {
    values.iter().map(|&(key, value)| (key, Lua::Number(value)))
}

fn sample_part(sample: String) -> Lua {
    Lua::fields([
        ("sample", Lua::Text(sample)),
        ("play_mode", Lua::Synth("FORWARD_LOOP")),
        ("amp", Lua::Number(SYNTH_LEVEL)),
        ("volume", Lua::Number(SYNTH_LEVEL)),
        ("shape", Lua::Synth("ADSR")),
    ])
    .with_fields(numbers(&SAMPLE_ENVELOPE))
}

fn noise_part() -> Lua {
    Lua::fields([("model", Lua::Synth(NOISE_MODEL))])
        .with_fields(numbers(&NOISE_CONTROLS))
        .with_fields([("shape", Lua::Synth("ADSR"))])
        .with_fields(numbers(&NOISE_ENVELOPE))
}

fn dampen_filter(dampen: u8) -> Vec<(&'static str, Lua)> {
    let cutoff = match dampen {
        0 => return Vec::new(),
        1 => DAMPEN_1_CUTOFF,
        _ => DAMPEN_2_CUTOFF,
    };
    vec![
        ("filter", Lua::Synth("LOWPASS")),
        ("cutoff", Lua::Number(cutoff)),
    ]
}

pub(super) fn instrument_file(
    project: &Project,
    played: FilteredInstrument,
    prefix: &str,
) -> String {
    let part = match sampled_built_in(project, played) {
        Some(built_in) => sample_part(sample_name(prefix, built_in)),
        None => noise_part(),
    };
    plain_data_file(
        HEADER,
        &part.with_fields(dampen_filter(played.dampen(project))),
    )
}
