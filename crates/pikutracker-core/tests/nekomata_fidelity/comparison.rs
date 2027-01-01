use crate::spectrum::power_spectrum;
use crate::support::wav::Recording;
use std::ops::Range;

const LOWEST_HZ: f64 = 100.0;
const BANDS_PER_OCTAVE: f64 = 3.0;
const BANDS: usize = 19;
const MASKED_DB: f64 = -30.0;
const NEAR_SILENT_DB: f64 = -40.0;

type Bands = [f64; BANDS];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Difference {
    pub bands_db: f64,
    pub level_db: f64,
}

pub fn difference(nekomata: &Recording, tracker: &Recording, window_seconds: f64) -> Difference {
    let windows: Vec<Bands> = windows(tracker, window_seconds).collect();
    let near_silent = power_ratio(NEAR_SILENT_DB) * windows.iter().map(loudest).fold(0.0, f64::max);
    assert!(near_silent > 0.0, "the tracker plays nothing");
    let mut band_differences = Vec::new();
    let mut levels = Vec::new();
    for (index, expected) in windows.iter().enumerate() {
        let heard = window_bands(nekomata, window_seconds, index);
        if loudest(expected).max(loudest(&heard)) < near_silent {
            continue;
        }
        let floor = near_silent.max(loudest(expected) * power_ratio(MASKED_DB));
        band_differences.push(mean_band_difference(&heard, expected, floor));
        if loudest(expected) >= near_silent {
            let level = |bands: &Bands| bands.iter().sum::<f64>().max(near_silent);
            levels.push(decibels(level(&heard) / level(expected)));
        }
    }
    Difference {
        bands_db: mean(&band_differences),
        level_db: median(levels),
    }
}

fn windows(recording: &Recording, seconds: f64) -> impl Iterator<Item = Bands> {
    (0..)
        .take_while(move |&index| window(recording, seconds, index).end <= recording.samples.len())
        .map(move |index| window_bands(recording, seconds, index))
}

fn window(recording: &Recording, seconds: f64, index: usize) -> Range<usize> {
    let sample = |window: usize| (window as f64 * seconds * f64::from(recording.rate)).round();
    sample(index) as usize..sample(index + 1) as usize
}

fn window_bands(recording: &Recording, seconds: f64, index: usize) -> Bands {
    let samples: Vec<f32> = window(recording, seconds, index)
        .map(|at| recording.samples.get(at).copied().unwrap_or(0.0))
        .collect();
    let spectrum = power_spectrum(&samples, recording.rate);
    std::array::from_fn(|band| {
        let edge = |band: usize| LOWEST_HZ * (band as f64 / BANDS_PER_OCTAVE).exp2();
        spectrum.power_between(edge(band)..edge(band + 1))
    })
}

fn loudest(bands: &Bands) -> f64 {
    bands.iter().copied().fold(0.0, f64::max)
}

fn mean_band_difference(heard: &Bands, expected: &Bands, floor: f64) -> f64 {
    let differences: Vec<f64> = heard
        .iter()
        .zip(expected)
        .map(|(heard, expected)| decibels(heard.max(floor) / expected.max(floor)).abs())
        .collect();
    mean(&differences)
}

fn mean(values: &[f64]) -> f64 {
    values.iter().sum::<f64>() / values.len() as f64
}

fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    let middle = values.len() / 2;
    if values.len().is_multiple_of(2) {
        f64::midpoint(values[middle - 1], values[middle])
    } else {
        values[middle]
    }
}

fn decibels(power_ratio: f64) -> f64 {
    10.0 * power_ratio.log10()
}

fn power_ratio(decibels: f64) -> f64 {
    10_f64.powf(decibels / 10.0)
}
