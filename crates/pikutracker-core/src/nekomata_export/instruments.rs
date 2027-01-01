use super::filtered_instrument::FilteredInstrument;
use super::lua::{Lua, plain_data_file};
use super::names::{file_prefix, sample_name};
use super::noise;
use super::slices::SLICES;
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
        _ => INST_TRIANGLE,
    }
}

pub(super) fn sfx_instrument(project: &Project, instrument: u8) -> Option<SfxInstrument> {
    match project.custom_instrument(instrument) {
        Some(CustomInstrument {
            sound: InstrumentSound::Sfx(sfx),
            ..
        }) => Some(sfx.clone()),
        None if is_custom(instrument) => Some(SfxInstrument::default()),
        _ => None,
    }
}

pub(super) fn is_sliced(project: &Project, sampled: FilteredInstrument) -> bool {
    sfx_instrument(project, sampled.instrument()).is_some()
}

pub(super) fn sampled_instrument(
    project: &Project,
    played: FilteredInstrument,
) -> FilteredInstrument {
    let instrument = played.instrument();
    if is_custom(instrument) && !is_sliced(project, played) {
        FilteredInstrument::unfiltered(stand_in(project, instrument))
    } else {
        played.undampened()
    }
}

pub(super) fn plays_noise(project: &Project, instrument: u8) -> bool {
    let played = FilteredInstrument::unfiltered(instrument);
    sampled_instrument(project, played).instrument() == INST_NOISE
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

fn numbers<'a>(
    values: &'a [(&'static str, f64)],
) -> impl Iterator<Item = (&'static str, Lua)> + 'a {
    values.iter().map(|&(key, value)| (key, Lua::Number(value)))
}

fn playing_once_or_looping(is_sliced: bool) -> Vec<(&'static str, Lua)> {
    if is_sliced {
        vec![
            ("play_mode", Lua::Synth("FORWARD")),
            ("slices", Lua::Number(f64::from(SLICES))),
        ]
    } else {
        vec![("play_mode", Lua::Synth("FORWARD_LOOP"))]
    }
}

fn sample_part(sample: String, amp: f64) -> Lua {
    Lua::fields([
        ("sample", Lua::Text(sample)),
        ("amp", Lua::Number(amp)),
        ("volume", Lua::Number(SYNTH_LEVEL)),
        ("shape", Lua::Synth("ADSR")),
    ])
    .with_fields(numbers(&SAMPLE_ENVELOPE))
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
    let sampled = sampled_instrument(project, played);
    let amp = if sampled.instrument() == INST_NOISE {
        noise::AMP
    } else {
        SYNTH_LEVEL
    };
    plain_data_file(
        HEADER,
        &sample_part(sample_name(prefix, project, sampled), amp)
            .with_fields(playing_once_or_looping(is_sliced(project, sampled)))
            .with_fields(dampen_filter(played.dampen(project))),
    )
}
