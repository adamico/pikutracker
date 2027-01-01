use super::instruments::sampled_built_in;
use super::noise;
use crate::project::{Phrase, Project, Step};
use crate::synth::INST_NOISE;

const EVEN_LEVEL: f64 = 1.0;

#[derive(Clone, Copy)]
pub(super) enum Level {
    Even,
    OfNoiseAt(i16),
}

impl Level {
    pub(super) fn volume(self, speed: f64) -> f64 {
        match self {
            Self::Even => EVEN_LEVEL,
            Self::OfNoiseAt(pitch) => noise::volume_at(pitch, speed),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Levels<'a> {
    project: &'a Project,
    transpose: i8,
}

impl<'a> Levels<'a> {
    pub(super) const fn at_transpose(project: &'a Project, transpose: i8) -> Self {
        Self { project, transpose }
    }

    pub(super) fn of(self, step: Step) -> Level {
        if follows_pitch(self.project, step) {
            Level::OfNoiseAt(i16::from(step.pitch()) + i16::from(self.transpose))
        } else {
            Level::Even
        }
    }
}

fn follows_pitch(project: &Project, step: Step) -> bool {
    sampled_built_in(project, step.instrument()) == INST_NOISE
}

pub(super) fn any_follows_pitch(project: &Project, phrase: &Phrase) -> bool {
    (0..phrase.length())
        .any(|index| phrase.sounds_at(index) && follows_pitch(project, phrase.step(index)))
}
