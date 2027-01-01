use crate::project::Step;
use crate::synth::{FX_FADE_IN, FX_FADE_OUT};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Fade {
    In,
    Out,
}

impl Fade {
    pub(super) fn of(step: Step) -> Option<Self> {
        match step.effect() {
            FX_FADE_IN => Some(Self::In),
            FX_FADE_OUT => Some(Self::Out),
            _ => None,
        }
    }

    pub(super) fn volume_at(self, progress: f64) -> f64 {
        match self {
            Self::In => progress,
            Self::Out => 1.0 - progress,
        }
    }
}
