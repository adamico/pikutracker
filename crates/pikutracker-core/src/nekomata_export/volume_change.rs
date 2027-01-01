use crate::project::{MAX_VOLUME, Step};
use crate::synth::{FX_FADE_IN, FX_FADE_OUT, FX_SLIDE};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct VolumeChange {
    from: u8,
    to: u8,
}

impl VolumeChange {
    pub(super) fn across(step: Step, volume_before: u8) -> Self {
        let volume = step.volume();
        let (from, to) = match step.effect() {
            FX_FADE_IN => (0, volume),
            FX_FADE_OUT => (volume, 0),
            FX_SLIDE if volume_before > 0 => (volume_before, volume),
            _ => (volume, volume),
        };
        Self { from, to }
    }

    pub(super) const fn is_silent(self) -> bool {
        self.from == 0 && self.to == 0
    }

    pub(super) const fn is_steady(self) -> bool {
        self.from == self.to
    }

    pub(super) fn volume_at(self, progress: f64) -> f64 {
        let (from, to) = (f64::from(self.from), f64::from(self.to));
        (from + (to - from) * progress) / f64::from(MAX_VOLUME)
    }
}
