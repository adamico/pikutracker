use std::f64::consts::{PI, TAU};
use std::ops::Range;

const ZERO_PADDING: usize = 8;

#[derive(Clone, Copy)]
struct Complex {
    re: f64,
    im: f64,
}

impl Complex {
    const ZERO: Self = Self { re: 0.0, im: 0.0 };

    fn turned(self, radians: f64) -> Self {
        let (sin, cos) = radians.sin_cos();
        Self {
            re: self.re * cos - self.im * sin,
            im: self.re * sin + self.im * cos,
        }
    }

    fn plus(self, other: Self) -> Self {
        Self {
            re: self.re + other.re,
            im: self.im + other.im,
        }
    }

    fn minus(self, other: Self) -> Self {
        Self {
            re: self.re - other.re,
            im: self.im - other.im,
        }
    }
}

pub struct Spectrum {
    hz_per_bin: f64,
    bins: Vec<f64>,
}

impl Spectrum {
    pub fn power_between(&self, hz: Range<f64>) -> f64 {
        let bin = |hz: f64| ((hz / self.hz_per_bin).ceil() as usize).min(self.bins.len());
        self.bins[bin(hz.start)..bin(hz.end)].iter().sum()
    }
}

pub fn power_spectrum(samples: &[f32], rate: u32) -> Spectrum {
    let size = (samples.len() * ZERO_PADDING).next_power_of_two();
    let mut wave = vec![Complex::ZERO; size];
    for (index, (slot, &sample)) in wave.iter_mut().zip(samples).enumerate() {
        let hann = (PI * index as f64 / samples.len() as f64).sin().powi(2);
        slot.re = f64::from(sample) * hann;
    }
    transform(&mut wave);
    let scale = 1.0 / (samples.len() as f64 * size as f64);
    Spectrum {
        hz_per_bin: f64::from(rate) / size as f64,
        bins: wave[..size / 2]
            .iter()
            .map(|bin| (bin.re * bin.re + bin.im * bin.im) * scale)
            .collect(),
    }
}

fn transform(wave: &mut [Complex]) {
    let size = wave.len();
    for index in 1..size {
        let reversed = index.reverse_bits() >> (usize::BITS - size.ilog2());
        if index < reversed {
            wave.swap(index, reversed);
        }
    }
    let mut half = 1;
    while half < size {
        for pair in wave.chunks_exact_mut(half * 2) {
            let (even, odd) = pair.split_at_mut(half);
            for (index, (even, odd)) in even.iter_mut().zip(odd).enumerate() {
                let turned = odd.turned(-TAU * index as f64 / (half * 2) as f64);
                (*even, *odd) = (even.plus(turned), even.minus(turned));
            }
        }
        half *= 2;
    }
}
