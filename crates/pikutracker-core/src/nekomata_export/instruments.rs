use super::filtered_instrument::FilteredInstrument;
use super::lua::{Lua, plain_data_file};
use super::names::{file_prefix, sample_name};
use super::noise;
use super::slices::SLICES;
use crate::project::{
    CustomInstrument, InstrumentSound, Phrase, Project, SfxInstrument, WaveformInstrument,
    slot_of_custom_instrument,
};
use crate::synth::INST_NOISE;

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
    sampled.is_noise_with_noiz() || sfx_instrument(project, sampled.instrument()).is_some()
}

pub(super) fn plays_from_slices(project: &Project, phrase: &Phrase, instrument: u8) -> bool {
    let played = FilteredInstrument::in_phrase(project, phrase.filters(), instrument);
    is_sliced(project, played.undampened())
}

pub(super) fn waveform_instrument(
    project: &Project,
    instrument: u8,
) -> Option<&WaveformInstrument> {
    match &project.custom_instrument(instrument)?.sound {
        InstrumentSound::Waveform(wave) => Some(wave),
        InstrumentSound::Sfx(_) => None,
    }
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
    let sampled = played.undampened();
    let amp = if sampled.instrument() == INST_NOISE && !sampled.is_noise_with_noiz() {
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
