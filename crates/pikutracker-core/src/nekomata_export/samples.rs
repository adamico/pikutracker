use super::filtered_instrument::FilteredInstrument;
use super::instruments::waveform_instrument;
use super::noise;
use super::wav::mono_wav;
use crate::player::{packed, waveform};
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

pub(super) fn looping_sample(project: &Project, sampled: FilteredInstrument) -> Vec<u8> {
    if let Some(wave) = waveform_instrument(project, sampled.instrument()) {
        return waveform_sample(wave);
    }
    if sampled.instrument() == INST_NOISE {
        return noise::looping_sample();
    }
    mono_wav(
        rate_playing_c4_at(AS_PLAYED),
        &built_in_wave(
            sampled.instrument(),
            packed(sampled.filters()),
            FRAMES_PER_CYCLE,
        ),
    )
}
