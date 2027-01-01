use super::filtered_instrument::FilteredInstrument;
use super::noise;
use super::wav::mono_wav;
use crate::player::packed;
use crate::synth::{INST_NOISE, MIDDLE_KEY, SAMPLE_RATE, built_in_wave, pitch_increment};

const FRAMES_PER_CYCLE: u32 = 256;

fn rate_playing_c4_at_its_pitch() -> u32 {
    let cycles_per_second = f64::from(pitch_increment(MIDDLE_KEY)) * f64::from(SAMPLE_RATE);
    (cycles_per_second * f64::from(FRAMES_PER_CYCLE)).round() as u32
}

pub(super) fn looping_sample(built_in: FilteredInstrument) -> Vec<u8> {
    if built_in.instrument() == INST_NOISE {
        return noise::looping_sample();
    }
    mono_wav(
        rate_playing_c4_at_its_pitch(),
        &built_in_wave(
            built_in.instrument(),
            packed(built_in.filters()),
            FRAMES_PER_CYCLE,
        ),
    )
}
