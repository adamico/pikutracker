use super::filtered_instrument::FilteredInstrument;
use super::lua::{Lua, plain_data_file};
use super::names::{file_prefix, sample_name};
use super::noise;
use super::sample_kind::SampleKind;
use super::slices::SLICES;
use crate::project::{Project, slot_of_custom_instrument};

const HEADER: &str =
    "Instrument file written by pikutracker's Nekomata Export, and kept once it exists.";
const SYNTH_LEVEL: f64 = 1.0;
const SAMPLE_ENVELOPE: [(&str, f64); 4] = [
    ("attack", 3.0),
    ("decay", 1.0),
    ("sustain", 1.0),
    ("release", 3.0),
];
const SFX_INSTRUMENT_SUFFIX: &str = "_sfx";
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
    let mut name = unfiltered_key(instrument).to_owned();
    let given_name = project
        .custom_instrument_name(instrument)
        .filter(|_| is_custom(instrument));
    if let Some(given_name) = given_name {
        name = format!("{name}_{}", file_prefix(given_name));
    }
    if let Some(SampleKind::SfxInstrument(_)) = played.sample_kind(project) {
        name.push_str(SFX_INSTRUMENT_SUFFIX);
    }
    played.named_after(&name)
}

pub(super) const fn is_custom(instrument: u8) -> bool {
    slot_of_custom_instrument(instrument).is_some()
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
    let kind = played.sample_kind(project);
    let amp = match kind {
        Some(SampleKind::Noise) => noise::AMP,
        _ => SYNTH_LEVEL,
    };
    plain_data_file(
        HEADER,
        &sample_part(sample_name(prefix, project, played.undampened()), amp)
            .with_fields(playing_once_or_looping(
                kind.is_some_and(SampleKind::is_sliced),
            ))
            .with_fields(dampen_filter(played.filters().dampen())),
    )
}
