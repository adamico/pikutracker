use super::commands::HOP_STOP;
use super::effects::{Effect, MISFIT_OF_A_LOST_EFFECT, Plan};
use super::held_notes::Pass;
use super::played::played_entries;
use super::steps;
use super::volume_change::VolumeChange;
use crate::project::{Phrase, PhraseId, Project, Tune};
use std::cmp::Ordering;
use std::collections::HashMap;

pub(super) const NEKOMATA_TICKS_PER_NEKOMATA_STEP: u32 = 6;
const MOST_SHARES: u8 = 8;
const UNSPLIT: u8 = 1;
const LONGEST_GLIDE: u8 = 0xFF;
pub(super) const LARGEST_DIGIT: u8 = 0xF;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Split {
    speed: u8,
    shares: u8,
}

#[derive(Clone, Debug, Default)]
pub(super) struct Splits(HashMap<PhraseId, Split>);

impl Splits {
    pub(super) fn of(project: &Project, tunes: &[Tune]) -> Self {
        let mut splits = HashMap::new();
        let in_tunes = played_entries(project, tunes).map(|played| played.phrase);
        for phrase in in_tunes.chain(project.loose_phrases()) {
            splits
                .entry(phrase)
                .or_insert_with(|| Split::of(project, project.phrase(phrase)));
        }
        Self(splits)
    }

    pub(super) fn of_phrase(&self, phrase: PhraseId) -> Split {
        self.0[&phrase]
    }
}

impl Split {
    fn of(project: &Project, phrase: &Phrase) -> Self {
        let unsplit = Self {
            speed: phrase.speed(),
            shares: UNSPLIT,
        };
        let unsplit_plan = Plan::of(project, phrase, unsplit);
        let plays_arpeggio_notes =
            unsplit_plan.writes_arpeggio_notes() || !unsplit_plan.lost_arpeggios.is_empty();
        let moves_within_a_step =
            volume_changes(phrase) || unsplit_plan.effects().any(Effect::changes_across_its_step);
        if !moves_within_a_step && !plays_arpeggio_notes {
            return unsplit;
        }
        let few_shares = UNSPLIT..=MOST_SHARES.min(phrase.speed());
        let many_shares = MOST_SHARES + 1..=if plays_arpeggio_notes {
            most_shares_for_an_arpeggio(phrase, &unsplit_plan)
        } else {
            MOST_SHARES
        };
        let preferred: Vec<u8> = if moves_within_a_step {
            few_shares.rev().chain(many_shares).collect()
        } else {
            few_shares.chain(many_shares).collect()
        };
        let mut candidates: Vec<(Self, (f64, bool))> = preferred
            .into_iter()
            .map(|shares| Self { shares, ..unsplit })
            .map(|split| (split, split.misfit(project, phrase, moves_within_a_step)))
            .collect();
        candidates
            .sort_by(|(_, left), (_, right)| left.partial_cmp(right).unwrap_or(Ordering::Equal));
        candidates
            .into_iter()
            .map(|(split, _)| split)
            .find(|split| split.keeps_hops_in_reach(project, phrase))
            .unwrap_or(unsplit)
    }

    fn keeps_hops_in_reach(self, project: &Project, phrase: &Phrase) -> bool {
        let Some(repeats) = phrase.phrase_loop() else {
            return true;
        };
        let reaches = |step| self.nekomata_steps(step) < HOP_STOP;
        reaches(repeats.end)
            || (reaches(repeats.start) && !steps::repeats_differ(project, phrase, self))
    }

    fn misfit(self, project: &Project, phrase: &Phrase, moves_within_a_step: bool) -> (f64, bool) {
        let plan = Plan::of(project, phrase, self);
        let unmoved = if moves_within_a_step && !self.is_split() && self.speed > 1 {
            MISFIT_OF_A_LOST_EFFECT
        } else {
            0.0
        };
        (
            plan.misfit.max(unmoved),
            moves_within_a_step && plan.writes_arpeggio_notes(),
        )
    }

    pub(super) fn holds_exact_digit(self, ticks: usize) -> bool {
        let nekomata_ticks = self.nekomata_ticks(ticks as f64);
        nekomata_ticks.fract() == 0.0 && (1.0..=f64::from(LARGEST_DIGIT)).contains(&nekomata_ticks)
    }

    pub(super) fn share_and_delay(self, ticks: usize) -> (usize, u32) {
        let nekomata_ticks = self.nekomata_ticks(ticks as f64).round() as u32;
        (
            (nekomata_ticks / NEKOMATA_TICKS_PER_NEKOMATA_STEP) as usize,
            nekomata_ticks % NEKOMATA_TICKS_PER_NEKOMATA_STEP,
        )
    }

    pub(super) fn ticks_before(self, share: usize, delay: u32) -> f64 {
        let nekomata_ticks = share as u32 * NEKOMATA_TICKS_PER_NEKOMATA_STEP + delay;
        f64::from(nekomata_ticks) * f64::from(self.speed)
            / f64::from(self.nekomata_ticks_per_step())
    }

    pub(super) const fn is_split(self) -> bool {
        self.shares > UNSPLIT
    }

    pub(super) fn shares(self) -> usize {
        usize::from(self.shares)
    }

    pub(super) fn nekomata_steps(self, steps: usize) -> usize {
        steps * self.shares()
    }

    pub(super) fn whole_nekomata_steps(self, ticks: u32) -> usize {
        (ticks * u32::from(self.shares) / u32::from(self.speed)) as usize
    }

    pub(super) fn nekomata_ticks_per_step(self) -> u32 {
        NEKOMATA_TICKS_PER_NEKOMATA_STEP * u32::from(self.shares)
    }

    pub(super) fn nekomata_ticks_per_share(self) -> f64 {
        f64::from(NEKOMATA_TICKS_PER_NEKOMATA_STEP)
    }

    pub(super) fn nekomata_ticks(self, ticks: f64) -> f64 {
        f64::from(self.nekomata_ticks_per_step()) * ticks / f64::from(self.speed)
    }

    pub(super) fn progress_before(self, share: usize) -> f64 {
        let speed = f64::from(self.speed);
        let middle_of_the_tick = share as f64 / f64::from(self.shares) - 0.5 / speed;
        middle_of_the_tick.clamp(0.0, (speed - 1.0) / speed)
    }

    pub(super) fn mean_progress(self, share: usize) -> f64 {
        let middle = (share as f64 + 0.5) / f64::from(self.shares);
        let half_a_tick = 0.5 / f64::from(self.speed);
        middle - half_a_tick
    }
}

fn most_shares_for_an_arpeggio(phrase: &Phrase, plan: &Plan) -> u8 {
    let for_a_glide = if plan.effects().any(|effect| effect == Effect::Glide) {
        LONGEST_GLIDE / NEKOMATA_TICKS_PER_NEKOMATA_STEP as u8
    } else {
        u8::MAX
    };
    for_a_glide.min(phrase.speed())
}

fn volume_changes(phrase: &Phrase) -> bool {
    (0..phrase.length())
        .flat_map(|index| Pass::BOTH.map(|pass| (index, pass.volume_before(phrase, index))))
        .any(|(index, before)| !VolumeChange::across(phrase.step(index), before).is_steady())
}
