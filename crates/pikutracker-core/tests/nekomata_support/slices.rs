use crate::support::wav::Recording;

pub const SLICES: usize = 88;
pub const CROSSFADE_SAMPLES: usize = 64;
const SLICE_OF_PITCH_0: i32 = 24;
const LARGEST_ERROR: f32 = 1.0 / 32_768.0;

pub fn slice(recording: &Recording, pitch: i32) -> &[f32] {
    let frames = recording.samples.len() / SLICES;
    let from = (pitch + SLICE_OF_PITCH_0) as usize * frames;
    &recording.samples[from..from + frames]
}

pub fn is_silent(samples: &[f32]) -> bool {
    samples.iter().all(|&sample| sample == 0.0)
}

pub fn filled_pitches(recording: &Recording) -> Vec<i32> {
    (0..SLICES as i32)
        .map(|slice| slice - SLICE_OF_PITCH_0)
        .filter(|&pitch| !is_silent(slice(recording, pitch)))
        .collect()
}

pub fn assert_plays(slice: &[f32], tracker: &[f32]) {
    assert!(
        slice.len() >= tracker.len(),
        "{} < {}",
        slice.len(),
        tracker.len()
    );
    for (index, (heard, expected)) in slice.iter().zip(tracker).enumerate() {
        assert!(
            (heard - expected).abs() <= LARGEST_ERROR,
            "sample {index}: {heard} against {expected}"
        );
    }
}
