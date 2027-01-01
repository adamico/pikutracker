use super::filtered_instrument::FilteredInstrument;
use super::noise;
use super::sample_kind::SampleKind;
use super::slices::Slices;
use super::wav::mono_wav;
use crate::player::{built_in_instrument_note, packed, sfx_instrument_note, waveform};
use crate::project::{Project, WaveformInstrument};
use crate::synth::{
    INST_NOISE, MIDDLE_KEY, SAMPLE_RATE, built_in_wave, drawn_wave, pitch_increment,
};

const FRAMES_PER_CYCLE: u32 = 256;
const AS_PLAYED: f64 = 1.0;
const AN_OCTAVE_LOWER: f64 = 0.5;

fn rate_playing_c4_at(pitch_factor: f64) -> u32 {
    let cycles_per_second = f64::from(pitch_increment(MIDDLE_KEY)) * f64::from(SAMPLE_RATE);
    (cycles_per_second * pitch_factor * f64::from(FRAMES_PER_CYCLE)).round() as u32
}

pub(super) fn sample(project: &Project, sampled: FilteredInstrument, slices: &Slices) -> Vec<u8> {
    match sampled.sample_kind(project) {
        Some(SampleKind::NoizNoise) => slices.filled_for(sampled).sample(|pitch, samples| {
            built_in_instrument_note(INST_NOISE, sampled.filters(), pitch, samples)
        }),
        Some(SampleKind::SfxInstrument(sfx)) => {
            let mut sfx = sfx.clone();
            sfx.filters.set_dampen(0);
            sfx.filters.set_reverb(0);
            slices
                .filled_for(sampled)
                .sample(|pitch, samples| sfx_instrument_note(&sfx, pitch, samples))
        }
        Some(SampleKind::DrawnWave(wave)) => waveform_sample(wave),
        Some(SampleKind::Noise) => noise::looping_sample(),
        Some(SampleKind::BuiltInWave) => built_in_sample(sampled),
        None => Vec::new(),
    }
}

fn waveform_sample(wave: &WaveformInstrument) -> Vec<u8> {
    let pitch_factor = if wave.bass {
        AN_OCTAVE_LOWER
    } else {
        AS_PLAYED
    };
    mono_wav(
        rate_playing_c4_at(pitch_factor),
        &drawn_wave(&waveform(wave), FRAMES_PER_CYCLE),
    )
}

fn built_in_sample(sampled: FilteredInstrument) -> Vec<u8> {
    mono_wav(
        rate_playing_c4_at(AS_PLAYED),
        &built_in_wave(
            sampled.instrument(),
            packed(sampled.filters()),
            FRAMES_PER_CYCLE,
        ),
    )
}
