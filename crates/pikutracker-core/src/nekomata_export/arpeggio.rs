use super::commands;
use super::filtered_instrument::FilteredInstrument;
use super::held_notes::HeldNotes;
use super::sample_kind::SampleKind;
use super::split::{LARGEST_DIGIT, Split};
use crate::project::{ARPEGGIO_GROUP, Phrase, Project, arpeggio_group_start};
use crate::synth::arpeggio_ticks_per_pitch;
use std::ops::Range;

const UNHEARD_DELAY_IN_TICKS: f64 = 0.25;

#[derive(Clone, Copy, PartialEq, Eq)]
struct Key {
    effect: u8,
    instrument: u8,
    cycle: [u8; ARPEGGIO_GROUP],
}

impl Key {
    fn of(project: &Project, phrase: &Phrase, index: usize) -> Option<Self> {
        FilteredInstrument::heard_at(project, phrase, index)?;
        let step = phrase.step(index);
        step.plays_arpeggio().then(|| Self {
            effect: step.effect(),
            instrument: step.instrument(),
            cycle: cycle_at(phrase, index),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ArpeggioStart {
    pub(super) pitch: u8,
    pub(super) arp: u8,
    pub(super) ticks_per_pitch: usize,
}

#[derive(Clone, Debug)]
pub(super) struct ArpeggioRun {
    pub(super) steps: Range<usize>,
    cycle: [u8; ARPEGGIO_GROUP],
    ticks_per_pitch: usize,
    speed: usize,
    repeats: Option<Range<usize>>,
    needs_notes: bool,
    instrument_starts: Vec<usize>,
}

fn cycle_at(phrase: &Phrase, index: usize) -> [u8; ARPEGGIO_GROUP] {
    let group = arpeggio_group_start(index);
    std::array::from_fn(|offset| phrase.step(group + offset).pitch())
}

fn pitch_at(cycle: [u8; ARPEGGIO_GROUP], ticks_per_pitch: usize, tick: usize) -> u8 {
    cycle[tick / ticks_per_pitch % ARPEGGIO_GROUP]
}

pub(super) fn pitches_heard_at(phrase: &Phrase, index: usize, phrase_ticks: u32) -> Vec<u8> {
    let speed = usize::from(phrase.speed());
    let ticks_per_pitch =
        arpeggio_ticks_per_pitch(phrase.step(index).effect(), i32::from(phrase.speed()));
    let end = ((index + 1) * speed).min(phrase_ticks as usize);
    let mut pitches: Vec<u8> = (index * speed..end)
        .map(|tick| pitch_at(cycle_at(phrase, index), ticks_per_pitch, tick))
        .collect();
    pitches.dedup();
    pitches
}

pub(super) fn runs(project: &Project, phrase: &Phrase) -> Vec<ArpeggioRun> {
    let mut runs: Vec<(Key, ArpeggioRun)> = Vec::new();
    let held_notes = HeldNotes::of_both_passes(project, phrase);
    let starts_an_instrument = |&index: &usize| held_notes.iter().any(|held| held.start_at(index));
    for index in 0..phrase.length() {
        let Some(key) = Key::of(project, phrase, index) else {
            continue;
        };
        match runs.last_mut() {
            Some((running, run)) if *running == key && run.steps.end == index => {
                run.steps.end += 1;
            }
            _ => runs.push((
                key,
                ArpeggioRun {
                    steps: index..index + 1,
                    cycle: key.cycle,
                    ticks_per_pitch: arpeggio_ticks_per_pitch(
                        key.effect,
                        i32::from(phrase.speed()),
                    ),
                    speed: usize::from(phrase.speed()),
                    repeats: phrase.phrase_loop(),
                    needs_notes: FilteredInstrument::in_phrase(
                        project,
                        phrase.filters(),
                        key.instrument,
                    )
                    .sample_kind(project)
                    .is_some_and(SampleKind::needs_a_note_per_pitch),
                    instrument_starts: (0..phrase.length()).filter(starts_an_instrument).collect(),
                },
            )),
        }
    }
    runs.into_iter().map(|(_, run)| run).collect()
}

impl ArpeggioRun {
    fn pitch_at(&self, tick: usize) -> u8 {
        pitch_at(self.cycle, self.ticks_per_pitch, tick)
    }

    pub(super) fn holds_one_pitch(&self) -> bool {
        self.cycle.iter().all(|&pitch| pitch == self.cycle[0])
    }

    pub(super) fn one_arp(&self, split: Split) -> Option<ArpeggioStart> {
        let first_tick = self.steps.start * self.speed;
        let [base, up, top, back]: [u8; ARPEGGIO_GROUP] =
            std::array::from_fn(|nth| self.pitch_at(first_tick + nth * self.ticks_per_pitch));
        let above = |pitch: u8| {
            pitch
                .checked_sub(base)
                .filter(|&interval| interval <= LARGEST_DIGIT)
        };
        let starts_on_a_change = first_tick.is_multiple_of(self.ticks_per_pitch);
        let fits = !self.needs_notes
            && up == back
            && starts_on_a_change
            && split.holds_exact_digit(self.ticks_per_pitch)
            && self.repeats_in_phase();
        let (up, top) = (above(up)?, above(top)?);
        fits.then_some(ArpeggioStart {
            pitch: base,
            arp: (up << 4) | top,
            ticks_per_pitch: self.ticks_per_pitch,
        })
    }

    fn repeats_in_phase(&self) -> bool {
        let Some(repeats) = self
            .repeats
            .as_ref()
            .filter(|repeats| self.steps.start < repeats.start && repeats.start < self.steps.end)
        else {
            return true;
        };
        let ticks = repeats.len() * self.speed;
        let moved_on = ticks / self.ticks_per_pitch;
        let same_pitches = (0..ARPEGGIO_GROUP)
            .all(|nth| self.cycle[(nth + moved_on) % ARPEGGIO_GROUP] == self.cycle[nth]);
        repeats.end <= self.steps.end && ticks.is_multiple_of(self.ticks_per_pitch) && same_pitches
    }

    pub(super) fn notes(&self, phrase: &Phrase, split: Split) -> Option<Vec<ArpeggioStep>> {
        self.steps
            .clone()
            .map(|index| self.step_notes(phrase, index, split))
            .collect()
    }

    fn step_notes(&self, phrase: &Phrase, index: usize, split: Split) -> Option<ArpeggioStep> {
        let starts_run = index == self.steps.start;
        let is_repeated_from = self
            .repeats
            .as_ref()
            .is_some_and(|repeats| repeats.start == index);
        let acts_at_its_start = starts_run
            || is_repeated_from
            || self.instrument_starts.contains(&index)
            || phrase.step(index).volume() != phrase.step(index - 1).volume();
        let first_tick = index * self.speed;
        let mut step = ArpeggioStep {
            starts_run,
            notes: Vec::new(),
            largest_error_in_ticks: 0.0,
        };
        if acts_at_its_start {
            step.notes.push(ArpeggioNote {
                pitch: self.pitch_at(first_tick),
                share: 0,
                delay: 0,
            });
        }
        let changes = (0..self.speed).filter(|ticks| {
            let tick = first_tick + ticks;
            tick.is_multiple_of(self.ticks_per_pitch)
                && !(*ticks == 0 && acts_at_its_start)
                && tick
                    .checked_sub(1)
                    .is_some_and(|before| self.pitch_at(before) != self.pitch_at(tick))
        });
        for ticks in changes {
            let (share, delay) = match split.share_and_delay(ticks) {
                (0, _) if acts_at_its_start => (1, 0),
                place => place,
            };
            let is_free = step.notes.last().is_none_or(|note| note.share < share);
            if !is_free || share >= split.shares() {
                return None;
            }
            let error_in_ticks = (split.ticks_before(share, delay) - ticks as f64).abs();
            step.largest_error_in_ticks = step.largest_error_in_ticks.max(error_in_ticks);
            step.notes.push(ArpeggioNote {
                pitch: self.pitch_at(first_tick + ticks),
                share,
                delay,
            });
        }
        Some(step)
    }

    pub(super) fn timing_error(&self, steps: &[ArpeggioStep]) -> f64 {
        let error_in_ticks = steps
            .iter()
            .map(|step| step.largest_error_in_ticks)
            .fold(0.0, f64::max);
        if error_in_ticks > UNHEARD_DELAY_IN_TICKS {
            error_in_ticks / self.ticks_per_pitch as f64
        } else {
            0.0
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct ArpeggioStep {
    pub(super) starts_run: bool,
    notes: Vec<ArpeggioNote>,
    largest_error_in_ticks: f64,
}

impl ArpeggioStep {
    pub(super) fn note_in(&self, share: usize) -> Option<ArpeggioNote> {
        self.notes.iter().find(|note| note.share == share).copied()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ArpeggioNote {
    pub(super) pitch: u8,
    share: usize,
    delay: u32,
}

impl ArpeggioNote {
    pub(super) fn ticks_into_its_step(self, split: Split) -> f64 {
        split.ticks_before(self.share, self.delay)
    }

    pub(super) fn delay_command(self) -> Option<String> {
        (self.delay > 0).then(|| commands::delay(self.delay))
    }
}
