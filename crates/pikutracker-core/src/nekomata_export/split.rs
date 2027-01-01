use super::effects::{self, Plan};
use super::fade::Fade;
use super::names::MOST_STEPS_IN_A_CUT_NAME;
use super::steps::HOP_STOP;
use crate::project::{Phrase, Project};
use crate::synth::FX_SLIDE;
use std::cmp::Ordering;

const NEKOMATA_TICKS_PER_NEKOMATA_STEP: u32 = 6;
const MOST_PARTS: u8 = 8;
const UNSPLIT: u8 = 1;
const LONGEST_GLIDE: usize = 0xFF;
pub(super) const LARGEST_DIGIT: u8 = 0xF;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Split {
    speed: u8,
    parts: u8,
}

impl Split {
    pub(super) fn of(project: &Project, phrase: &Phrase) -> Self {
        let unsplit = Self {
            speed: phrase.speed(),
            parts: UNSPLIT,
        };
        let unsplit_plan = Plan::of(project, phrase, unsplit);
        let plays_arpeggio_notes =
            unsplit_plan.writes_arpeggio_notes() || !unsplit_plan.lost_arpeggios.is_empty();
        let fades = holds_a_fade(phrase);
        if !fades && !plays_arpeggio_notes {
            return unsplit;
        }
        let few_parts = UNSPLIT..=MOST_PARTS.min(phrase.speed());
        let many_parts = MOST_PARTS + 1..=if plays_arpeggio_notes {
            most_parts_for_an_arpeggio(phrase)
        } else {
            MOST_PARTS
        };
        let preferred: Vec<u8> = if fades {
            few_parts.rev().chain(many_parts).collect()
        } else {
            few_parts.chain(many_parts).collect()
        };
        preferred
            .into_iter()
            .map(|parts| Self { parts, ..unsplit })
            .map(|split| (split, split.misfit(project, phrase, fades)))
            .min_by(|(_, left), (_, right)| left.partial_cmp(right).unwrap_or(Ordering::Equal))
            .map_or(unsplit, |(split, _)| split)
    }

    fn misfit(self, project: &Project, phrase: &Phrase, fades: bool) -> (f64, bool) {
        let plan = Plan::of(project, phrase, self);
        let flat_fade = if fades && !self.is_split() && self.speed > 1 {
            effects::LOST
        } else {
            0.0
        };
        (
            plan.timing_error.max(flat_fade),
            fades && plan.writes_arpeggio_notes(),
        )
    }

    pub(super) fn holds_exact_digit(self, ticks: usize) -> bool {
        let nekomata_ticks = self.nekomata_ticks(ticks as f64);
        nekomata_ticks.fract() == 0.0 && (1.0..=f64::from(LARGEST_DIGIT)).contains(&nekomata_ticks)
    }

    pub(super) fn part_and_delay(self, ticks: usize) -> (usize, u32) {
        let nekomata_ticks = self.nekomata_ticks(ticks as f64).round() as u32;
        (
            (nekomata_ticks / NEKOMATA_TICKS_PER_NEKOMATA_STEP) as usize,
            nekomata_ticks % NEKOMATA_TICKS_PER_NEKOMATA_STEP,
        )
    }

    pub(super) fn ticks_before(self, part: usize, delay: u32) -> f64 {
        let nekomata_ticks = part as u32 * NEKOMATA_TICKS_PER_NEKOMATA_STEP + delay;
        f64::from(nekomata_ticks) * f64::from(self.speed)
            / f64::from(self.nekomata_ticks_per_step())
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

fn most_parts_for_an_arpeggio(phrase: &Phrase) -> u8 {
    let for_the_loop = phrase.phrase_loop().map_or(usize::MAX, |repeats| {
        let for_the_hop = (HOP_STOP - 1) / repeats.start.max(1);
        for_the_hop.min(MOST_STEPS_IN_A_CUT_NAME / repeats.end)
    });
    let slides = (0..phrase.length())
        .map(|index| phrase.step(index))
        .any(|step| !step.is_silent() && step.effect() == FX_SLIDE);
    let for_a_slide = if slides {
        LONGEST_GLIDE / NEKOMATA_TICKS_PER_NEKOMATA_STEP as usize
    } else {
        usize::MAX
    };
    for_the_loop
        .min(for_a_slide)
        .min(usize::from(phrase.speed())) as u8
}

fn holds_a_fade(phrase: &Phrase) -> bool {
    (0..phrase.length())
        .map(|index| phrase.step(index))
        .any(|step| !step.is_silent() && Fade::of(step).is_some())
}
