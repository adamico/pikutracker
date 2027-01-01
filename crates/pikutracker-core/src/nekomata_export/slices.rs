use super::filtered_instrument::FilteredInstrument;
use super::held_notes::{HeldNote, HeldNotes, Pass};
use super::played::played_entries;
use super::wav::mono_wav;
use crate::project::{Phrase, Project, Tune};
use crate::synth::{CROSSFADE_LENGTH, SAMPLE_RATE, SAMPLES_PER_TICK};
use std::collections::BTreeMap;
use std::ops::RangeInclusive;

pub(super) const SLICES: u8 = 88;
const SLICE_OF_PITCH_0: i16 = 24;
const SLICED_PITCHES: RangeInclusive<i16> =
    -SLICE_OF_PITCH_0..=SLICES as i16 - 1 - SLICE_OF_PITCH_0;
const LAST_CUE: f64 = 255.0;
const UNHEARD_CUE_ERROR_IN_TICKS: f64 = 1.0;

#[derive(Clone, Copy, Debug)]
pub(super) struct Cue {
    place: u8,
    pub(super) is_misplaced: bool,
}

impl Cue {
    pub(super) fn command(self) -> Option<String> {
        (self.place > 0).then(|| format!("STA{:02X}", self.place))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct FilledSlices {
    pitches: Option<RangeInclusive<i16>>,
    longest_ticks: u32,
}

impl FilledSlices {
    fn fill(&mut self, pitch: i16) {
        let (lowest, highest) = self
            .pitches
            .as_ref()
            .map_or((pitch, pitch), |filled| (*filled.start(), *filled.end()));
        self.pitches = Some(lowest.min(pitch)..=highest.max(pitch));
    }

    fn samples_per_slice(&self) -> usize {
        self.longest_ticks as usize * SAMPLES_PER_TICK as usize + CROSSFADE_LENGTH
    }

    pub(super) fn cue_after(&self, ticks: f64) -> Cue {
        let slice_ticks = self.samples_per_slice() as f64 / f64::from(SAMPLES_PER_TICK);
        let ticks = ticks.min(slice_ticks);
        let place = (ticks / slice_ticks * LAST_CUE).round() as u8;
        let error_in_ticks = (f64::from(place) / LAST_CUE * slice_ticks - ticks).abs();
        Cue {
            place,
            is_misplaced: error_in_ticks > UNHEARD_CUE_ERROR_IN_TICKS,
        }
    }

    pub(super) fn sample(&self, play: impl Fn(i16, usize) -> Vec<f32>) -> Vec<u8> {
        let length = self.samples_per_slice();
        let samples: Vec<f32> = SLICED_PITCHES
            .flat_map(|pitch| {
                let is_filled = self
                    .pitches
                    .as_ref()
                    .is_some_and(|filled| filled.contains(&pitch));
                if is_filled {
                    play(pitch, length)
                } else {
                    vec![0.0; length]
                }
            })
            .collect();
        mono_wav(SAMPLE_RATE, &samples)
    }
}

#[derive(Clone, Debug, Default)]
pub(super) struct Slices {
    filled: BTreeMap<FilteredInstrument, FilledSlices>,
}

impl Slices {
    pub(super) fn of(project: &Project, tunes: &[Tune]) -> Self {
        let mut slices = Self::default();
        for played in played_entries(project, tunes) {
            let phrase = project.phrase(played.phrase);
            slices.add(project, phrase, played.transpose, played.row_ticks);
        }
        for phrase in project.loose_phrases() {
            let phrase = project.phrase(phrase);
            slices.add(project, phrase, 0, phrase.ticks());
        }
        slices
    }

    fn add(&mut self, project: &Project, phrase: &Phrase, transpose: i8, ticks: u32) {
        for note in HeldNotes::of_both_passes(project, phrase)
            .into_iter()
            .flat_map(HeldNotes::into_notes)
            .filter(|note| !note.steps_started(phrase, ticks).is_empty())
        {
            let filled = self.filled.entry(note.sampled).or_default();
            let mut is_heard = false;
            for pitch in note
                .steps_started(phrase, ticks)
                .flat_map(|index| note.pitches_heard_at(phrase, index, ticks))
                .map(|pitch| transposed_pitch(pitch, transpose))
                .filter(|pitch| SLICED_PITCHES.contains(pitch))
            {
                is_heard = true;
                filled.fill(pitch);
            }
            if is_heard {
                filled.longest_ticks = filled.longest_ticks.max(note.heard_ticks(phrase, ticks));
            }
        }
    }

    pub(super) fn filled_for(&self, sampled: FilteredInstrument) -> FilledSlices {
        self.filled.get(&sampled).cloned().unwrap_or_default()
    }
}

#[derive(Clone, Copy)]
pub(super) struct SlicedProject<'a> {
    pub(super) project: &'a Project,
    pub(super) slices: &'a Slices,
    pub(super) spare_instrument: FilteredInstrument,
}

fn transposed_pitch(pitch: u8, transpose: i8) -> i16 {
    i16::from(pitch) + i16::from(transpose)
}

pub(super) fn steps_past_the_slices(
    project: &Project,
    phrase: &Phrase,
    transpose: i8,
    ticks: u32,
) -> Vec<usize> {
    let too_far = |note: &HeldNote, index| -> Vec<u8> {
        note.pitches_heard_at(phrase, index, ticks)
            .into_iter()
            .filter(|&pitch| !SLICED_PITCHES.contains(&transposed_pitch(pitch, transpose)))
            .collect()
    };
    let mut steps = Vec::new();
    for note in HeldNotes::of(project, phrase, Pass::First).into_notes() {
        let mut already_silent = Vec::new();
        for index in note.steps_started(phrase, ticks) {
            let silent = too_far(&note, index);
            if !silent.is_empty() && silent != already_silent {
                steps.push(index);
            }
            already_silent = silent;
        }
    }
    steps
}
