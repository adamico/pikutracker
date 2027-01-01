use super::filtered_instrument::FilteredInstrument;
use super::noise;
use super::sample_kind::SampleKind;
use crate::project::{Filters, Phrase, Project};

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
    FilteredInstrument::in_phrase(project, phrase_filters, instrument)
        .sample_kind(project)
        .is_some_and(SampleKind::follows_pitch)
}

pub(super) fn any_follows_pitch(project: &Project, phrase: &Phrase) -> bool {
    (0..phrase.length()).any(|index| {
        FilteredInstrument::heard_at(project, phrase, index)
            .and_then(|played| played.sample_kind(project))
            .is_some_and(SampleKind::follows_pitch)
    })
}
