use super::filtered_instrument::FilteredInstrument;
use super::instruments::is_sliced;
use super::noise;
use crate::project::{Filters, Phrase, Project};
use crate::synth::INST_NOISE;

const EVEN_LEVEL: f64 = 1.0;

#[derive(Clone, Copy)]
pub(super) struct Levels<'a> {
    project: &'a Project,
    phrase_filters: Filters,
    transpose: i8,
}

impl<'a> Levels<'a> {
    pub(super) const fn at_transpose(project: &'a Project, phrase: &Phrase, transpose: i8) -> Self {
        Self {
            project,
            phrase_filters: phrase.filters(),
            transpose,
        }
    }

    pub(super) fn volume(self, instrument: u8, pitch: u8, speed: f64) -> f64 {
        if follows_pitch(self.project, self.phrase_filters, instrument) {
            noise::volume_at(i16::from(pitch) + i16::from(self.transpose), speed)
        } else {
            EVEN_LEVEL
        }
    }
}

pub(super) fn follows_pitch(project: &Project, phrase_filters: Filters, instrument: u8) -> bool {
    let played = FilteredInstrument::in_phrase(project, phrase_filters, instrument);
    instrument == INST_NOISE && !is_sliced(project, played)
}

pub(super) fn any_follows_pitch(project: &Project, phrase: &Phrase) -> bool {
    (0..phrase.length()).any(|index| {
        phrase.sounds_at(index)
            && follows_pitch(project, phrase.filters(), phrase.step(index).instrument())
    })
}
