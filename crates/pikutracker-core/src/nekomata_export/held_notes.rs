use super::filtered_instrument::FilteredInstrument;
use super::instruments::{is_sliced, sfx_instrument};
use crate::player::sfx_instrument_ticks;
use crate::project::{ARPEGGIO_GROUP, Phrase, Project, arpeggio_group_start};
use crate::synth::{FX_DROP, FX_FADE_IN};
use std::ops::Range;

pub(super) struct HeldNote {
    pub(super) sampled: FilteredInstrument,
    pub(super) steps: Range<usize>,
    last_pitch: u8,
    instrument_ticks: Option<u32>,
    ticks_before_it_starts: u32,
    starts_before_its_step: bool,
}

pub(super) struct HeldNotes<'a> {
    phrase: &'a Phrase,
    notes: Vec<HeldNote>,
}

impl HeldNote {
    fn starting(project: &Project, phrase: &Phrase, index: usize) -> Option<Self> {
        let step = phrase.step(index);
        let played = FilteredInstrument::in_phrase(project, phrase.filters(), step.instrument());
        let sampled = played.undampened();
        is_sliced(project, sampled).then(|| Self {
            sampled,
            steps: index..index + 1,
            last_pitch: step.pitch(),
            instrument_ticks: sfx_instrument(project, sampled.instrument())
                .and_then(|sfx| sfx_instrument_ticks(&sfx)),
            ticks_before_it_starts: u32::from(step.effect() == FX_FADE_IN),
            starts_before_its_step: repeats_from(phrase, index),
        })
    }

    fn ticks_before(&self, phrase: &Phrase, index: usize) -> u32 {
        let ticks = (index - self.steps.start) as u32 * u32::from(phrase.speed());
        ticks.saturating_sub(self.ticks_before_it_starts)
    }

    fn has_ended_before(&self, phrase: &Phrase, index: usize) -> bool {
        let ticks = self.ticks_before(phrase, index);
        self.instrument_ticks.is_some_and(|instrument_ticks| {
            instrument_ticks < ticks || (instrument_ticks == ticks && self.starts_before_its_step)
        })
    }

    fn goes_on_at(&self, phrase: &Phrase, index: usize) -> bool {
        let step = phrase.step(index);
        let same_pitch = self.last_pitch == step.pitch();
        let goes_on_to_pitch = match step.effect() {
            _ if self.sampled.is_noise_with_noiz() => same_pitch,
            FX_DROP => !same_pitch,
            FX_FADE_IN => false,
            _ => same_pitch,
        };
        self.steps.end == index
            && !repeats_from(phrase, index)
            && self.sampled.instrument() == step.instrument()
            && goes_on_to_pitch
            && !self.has_ended_before(phrase, index)
    }

    pub(super) fn heard_ticks(&self, phrase: &Phrase, phrase_ticks: u32) -> u32 {
        let speed = u32::from(phrase.speed());
        let end = (self.steps.end as u32 * speed).min(phrase_ticks);
        let held = end.saturating_sub(self.steps.start as u32 * speed);
        self.instrument_ticks.map_or(held, |ticks| ticks.min(held))
    }

    pub(super) fn starts_before(&self, phrase: &Phrase, phrase_ticks: u32) -> bool {
        (self.steps.start as u32 * u32::from(phrase.speed())) < phrase_ticks
    }

    pub(super) fn pitches(&self, phrase: &Phrase) -> Vec<u8> {
        self.steps
            .clone()
            .flat_map(|index| {
                let heard =
                    if phrase.step(index).plays_arpeggio() && !self.sampled.is_noise_with_noiz() {
                        let group = arpeggio_group_start(index);
                        group..group + ARPEGGIO_GROUP
                    } else {
                        index..index + 1
                    };
                heard.map(|index| phrase.step(index).pitch())
            })
            .collect()
    }
}

fn repeats_from(phrase: &Phrase, index: usize) -> bool {
    phrase
        .phrase_loop()
        .is_some_and(|repeats| repeats.start == index)
}

impl<'a> HeldNotes<'a> {
    pub(super) fn of(project: &Project, phrase: &'a Phrase) -> Self {
        let mut notes: Vec<HeldNote> = Vec::new();
        for index in (0..phrase.length()).filter(|&index| phrase.sounds_at(index)) {
            match notes.last_mut() {
                Some(held) if held.goes_on_at(phrase, index) => {
                    held.steps.end += 1;
                    held.last_pitch = phrase.step(index).pitch();
                }
                last => {
                    let plays_again_in_time = last
                        .filter(|last| last.steps.end == index)
                        .is_some_and(|last| last.has_ended_before(phrase, index));
                    if let Some(mut note) = HeldNote::starting(project, phrase, index) {
                        note.starts_before_its_step |= plays_again_in_time;
                        notes.push(note);
                    }
                }
            }
        }
        Self { phrase, notes }
    }

    pub(super) fn into_notes(self) -> Vec<HeldNote> {
        self.notes
    }

    pub(super) fn instrument_ticks_before(&self, index: usize) -> Option<u32> {
        self.notes
            .iter()
            .find(|note| note.steps.contains(&index))
            .map(|note| note.ticks_before(self.phrase, index))
    }
}
