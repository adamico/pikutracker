use super::wav::mono_wav;
use crate::project::MAX_PITCH;
use crate::synth::{
    MIDDLE_KEY, OUTPUT_GAIN, SAMPLE_RATE, looping_noise, noise_loudness, pitch_increment,
    slowed_noise_loudness,
};

const FRAMES_PER_SECOND: u32 = 2 * SAMPLE_RATE;
const SECONDS_AT_C4: u32 = 10;
const LOUDEST_PITCH: i16 = MAX_PITCH as i16;
pub(super) const AMP: f64 = 4.0;

pub(super) fn volume_at(pitch: i16, speed: f64) -> f64 {
    f64::from((slowed_noise_loudness(pitch, speed as f32) / noise_loudness(LOUDEST_PITCH)).min(1.0))
}

fn rms(samples: &[f32]) -> f64 {
    let squares: f64 = samples
        .iter()
        .map(|&sample| f64::from(sample).powi(2))
        .sum();
    (squares / samples.len() as f64).sqrt()
}

pub(super) fn looping_sample() -> Vec<u8> {
    let cycles_per_frame =
        pitch_increment(MIDDLE_KEY) * SAMPLE_RATE as f32 / FRAMES_PER_SECOND as f32;
    let noise = looping_noise(
        (SECONDS_AT_C4 * FRAMES_PER_SECOND) as usize,
        cycles_per_frame,
    );
    let wanted = f64::from(OUTPUT_GAIN * noise_loudness(LOUDEST_PITCH)) / AMP;
    let gain = (wanted / rms(&noise)) as f32;
    let levelled: Vec<f32> = noise.into_iter().map(|sample| sample * gain).collect();
    mono_wav(FRAMES_PER_SECOND, &levelled)
}
