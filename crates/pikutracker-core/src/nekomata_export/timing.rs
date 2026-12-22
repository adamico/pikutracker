use crate::synth::{SAMPLE_RATE, SAMPLES_PER_TICK};
use std::collections::BTreeMap;

const SECONDS_PER_MINUTE: f64 = 60.0;
const STEPS_PER_BEAT_AT_THE_COMMON_SPEED: f64 = 4.0;

#[derive(Clone, Copy, Debug)]
pub(super) struct Tempo {
    common_speed: u8,
}

impl Tempo {
    pub(super) fn for_steps_played(played: impl IntoIterator<Item = (u8, usize)>) -> Self {
        let mut counts: BTreeMap<u8, usize> = BTreeMap::new();
        for (speed, steps) in played {
            *counts.entry(speed).or_default() += steps;
        }
        let common_speed = counts
            .iter()
            .max_by_key(|&(&speed, &count)| (count, std::cmp::Reverse(speed)))
            .map_or(1, |(&speed, _)| speed);
        Self { common_speed }
    }

    pub(super) fn bpm(self) -> f64 {
        let ticks_per_second = f64::from(SAMPLE_RATE) / f64::from(SAMPLES_PER_TICK);
        SECONDS_PER_MINUTE * ticks_per_second
            / (STEPS_PER_BEAT_AT_THE_COMMON_SPEED * f64::from(self.common_speed))
    }

    pub(super) fn steps_per_beat(self, speed: u8) -> f64 {
        STEPS_PER_BEAT_AT_THE_COMMON_SPEED * f64::from(self.common_speed) / f64::from(speed)
    }
}
