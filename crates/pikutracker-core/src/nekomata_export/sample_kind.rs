use super::filtered_instrument::FilteredInstrument;
use super::instruments::is_custom;
use crate::project::{InstrumentSound, Project, SfxInstrument, WaveformInstrument};
use crate::synth::INST_NOISE;

#[derive(Clone, Copy, Debug)]
pub(super) enum SampleKind<'a> {
    BuiltInWave,
    Noise,
    NoizNoise,
    DrawnWave(&'a WaveformInstrument),
    SfxInstrument(&'a SfxInstrument),
}

impl<'a> SampleKind<'a> {
    pub(super) fn of(project: &'a Project, played: FilteredInstrument) -> Option<Self> {
        let instrument = played.instrument();
        if is_custom(instrument) {
            return Some(match &project.custom_instrument(instrument)?.sound {
                InstrumentSound::Waveform(wave) => Self::DrawnWave(wave),
                InstrumentSound::Sfx(sfx) => Self::SfxInstrument(sfx),
            });
        }
        Some(match instrument {
            INST_NOISE if played.filters().noiz() => Self::NoizNoise,
            INST_NOISE => Self::Noise,
            _ => Self::BuiltInWave,
        })
    }

    pub(super) const fn is_sliced(self) -> bool {
        matches!(self, Self::NoizNoise | Self::SfxInstrument(_))
    }

    pub(super) const fn needs_a_note_per_pitch(self) -> bool {
        self.is_sliced() || self.follows_pitch()
    }

    pub(super) const fn follows_pitch(self) -> bool {
        matches!(self, Self::Noise)
    }
}
