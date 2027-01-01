use super::effects;
use super::fade::Fade;
use crate::project::Phrase;

const NEKOMATA_TICKS_PER_NEKOMATA_STEP: u32 = 6;
const MOST_PARTS: u8 = 8;
const UNSPLIT: u8 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Split {
    speed: u8,
    parts: u8,
}

impl Split {
    pub(super) fn of(phrase: &Phrase) -> Self {
        let speed = phrase.speed().max(1);
        let most_parts = if needs_split(phrase) {
            MOST_PARTS.min(speed)
        } else {
            UNSPLIT
        };
        let effects = effects::effects(phrase);
        let timing_error = |split: Self| {
            effects
                .iter()
                .map(|effect| effect.timing_error(split))
                .fold(0.0, f64::max)
        };
        (UNSPLIT..=most_parts)
            .rev()
            .map(|parts| Self { speed, parts })
            .min_by(|&left, &right| timing_error(left).total_cmp(&timing_error(right)))
            .unwrap_or(Self {
                speed,
                parts: UNSPLIT,
            })
    }

    pub(super) const fn is_split(self) -> bool {
        self.parts > UNSPLIT
    }

    pub(super) fn parts(self) -> usize {
        usize::from(self.parts)
    }

    pub(super) fn nekomata_steps(self, steps: usize) -> usize {
        steps * self.parts()
    }

    pub(super) fn whole_nekomata_steps(self, ticks: u32) -> usize {
        (ticks * u32::from(self.parts) / u32::from(self.speed)) as usize
    }

    pub(super) fn nekomata_ticks_per_step(self) -> u32 {
        NEKOMATA_TICKS_PER_NEKOMATA_STEP * u32::from(self.parts)
    }

    pub(super) fn nekomata_ticks(self, ticks: f64) -> f64 {
        f64::from(self.nekomata_ticks_per_step()) * ticks / f64::from(self.speed)
    }

    pub(super) fn mean_progress(self, part: usize) -> f64 {
        let middle = (part as f64 + 0.5) / f64::from(self.parts);
        let half_a_tick = 0.5 / f64::from(self.speed);
        middle - half_a_tick
    }
}

fn needs_split(phrase: &Phrase) -> bool {
    holds_a_fade(phrase)
}

fn holds_a_fade(phrase: &Phrase) -> bool {
    (0..phrase.length())
        .map(|index| phrase.step(index))
        .any(|step| !step.is_silent() && Fade::of(step).is_some())
}
