use crate::comparison::{Difference, difference};
use crate::support::wav::Recording;
use pikutracker_core::synth::SAMPLE_RATE;
use std::f64::consts::TAU;

const NEKOMATA_RATE: u32 = 48_000;
const WINDOW_SECONDS: f64 = 0.1;
const LOUD: f64 = 0.5;
const SILENT: f64 = 0.0;
const BANDS: f64 = 19.0;
const INAUDIBLE: f64 = LOUD * 0.001;

fn tone(rate: u32, amplitudes: &[f64]) -> Recording {
    let window = (WINDOW_SECONDS * f64::from(rate)) as usize;
    let samples = (0..amplitudes.len() * window)
        .map(|index| {
            let wave = (TAU * 440.0 * index as f64 / f64::from(rate)).sin();
            (amplitudes[index / window] * wave) as f32
        })
        .collect();
    Recording { rate, samples }
}

fn compared(in_nekomata: &[f64], in_the_tracker: &[f64]) -> Difference {
    difference(
        &tone(NEKOMATA_RATE, in_nekomata),
        &tone(SAMPLE_RATE, in_the_tracker),
        WINDOW_SECONDS,
    )
}

fn assert_near(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 0.1,
        "{actual} is not {expected}"
    );
}

#[test]
fn the_same_sound_at_another_rate_has_no_difference() {
    let same = compared(&[LOUD; 4], &[LOUD; 4]);
    assert_near(same.bands_db, 0.0);
    assert_near(same.level_db, 0.0);
}

#[test]
fn a_sound_at_half_the_amplitude_is_6_db_too_quiet() {
    assert_near(compared(&[LOUD / 2.0; 4], &[LOUD; 4]).level_db, -6.02);
}

#[test]
fn a_missing_overtone_counts_in_its_band_alone() {
    let fundamental = tone(SAMPLE_RATE, &[LOUD; 4]);
    let mut bright = fundamental.clone();
    for (index, sample) in bright.samples.iter_mut().enumerate() {
        let wave = (TAU * 3_500.0 * index as f64 / f64::from(SAMPLE_RATE)).sin();
        *sample += (LOUD * 0.1 * wave) as f32;
    }
    let heard_above_the_floor = 10.0;
    let missing = difference(&fundamental, &bright, WINDOW_SECONDS);
    assert_near(missing.bands_db, heard_above_the_floor / BANDS);
}

#[test]
fn a_window_near_silent_on_both_sides_is_left_out() {
    let audible = compared(&[LOUD / 2.0, LOUD], &[LOUD, LOUD]);
    let with_silence = compared(
        &[LOUD / 2.0, LOUD, SILENT, INAUDIBLE],
        &[LOUD, LOUD, INAUDIBLE, SILENT],
    );
    assert_near(with_silence.bands_db, audible.bands_db);
    assert_near(with_silence.level_db, audible.level_db);
}

#[test]
fn a_sound_where_the_tracker_is_silent_counts() {
    let extra = compared(&[LOUD, LOUD], &[LOUD, SILENT]);
    let heard_above_near_silence = 40.0;
    let windows = 2.0;
    assert_near(extra.bands_db, heard_above_near_silence / BANDS / windows);
}

#[test]
fn a_silence_where_the_tracker_sounds_counts() {
    let missing = compared(&[LOUD, SILENT], &[LOUD, LOUD]);
    let lost_above_the_floor = 30.0;
    let windows = 2.0;
    assert_near(missing.bands_db, lost_above_the_floor / BANDS / windows);
}

#[test]
fn a_recording_that_ends_early_is_silent_from_there() {
    assert_eq!(
        compared(&[LOUD], &[LOUD, LOUD]),
        compared(&[LOUD, SILENT], &[LOUD, LOUD])
    );
}
