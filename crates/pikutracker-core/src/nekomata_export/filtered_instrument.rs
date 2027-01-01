use super::instruments::is_custom;
use super::sample_kind::SampleKind;
use crate::project::{CustomInstrument, Filters, InstrumentSound, Phrase, Project};
use crate::synth::INST_NOISE;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct FilteredInstrument {
    instrument: u8,
    filters: Filters,
}

impl FilteredInstrument {
    pub(super) fn in_phrase(project: &Project, phrase_filters: Filters, instrument: u8) -> Self {
        Self {
            instrument,
            filters: if is_custom(instrument) {
                heard_on_custom_instrument(phrase_filters, own_dampen(project, instrument))
            } else {
                heard_on_built_in_instrument(phrase_filters, instrument)
            },
        }
    }

    pub(super) fn heard_at(project: &Project, phrase: &Phrase, index: usize) -> Option<Self> {
        let played = Self::in_phrase(project, phrase.filters(), phrase.step(index).instrument());
        (phrase.sounds_at(index) && played.sample_kind(project).is_some()).then_some(played)
    }

    pub(super) fn sample_kind(self, project: &Project) -> Option<SampleKind<'_>> {
        SampleKind::of(project, self)
    }

    pub(super) const fn instrument(self) -> u8 {
        self.instrument
    }

    pub(super) const fn filters(self) -> Filters {
        self.filters
    }

    pub(super) const fn is_noise_with_noiz(self) -> bool {
        self.instrument == INST_NOISE && self.filters.noiz()
    }

    pub(super) fn undampened(self) -> Self {
        let mut filters = self.filters;
        filters.set_dampen(0);
        Self { filters, ..self }
    }

    pub(super) fn named_after(self, name: &str) -> String {
        let switch = |filter: &str, is_on: bool| is_on.then(|| filter.to_owned());
        let level = |filter: &str, level: u8| (level > 0).then(|| format!("{filter}{level}"));
        std::iter::once(name.to_owned())
            .chain(switch("noiz", self.filters.noiz()))
            .chain(switch("buzz", self.filters.buzz()))
            .chain(level("detune", self.filters.detune()))
            .chain(level("dampen", self.filters.dampen()))
            .collect::<Vec<_>>()
            .join("_")
    }
}

fn heard_on_built_in_instrument(phrase_filters: Filters, instrument: u8) -> Filters {
    let mut heard = Filters::default();
    heard.set_dampen(phrase_filters.dampen().into());
    if instrument == INST_NOISE {
        heard.set_noiz(phrase_filters.noiz());
    } else {
        heard.set_buzz(phrase_filters.buzz());
        heard.set_detune(phrase_filters.detune().into());
    }
    heard
}

fn heard_on_custom_instrument(phrase_filters: Filters, own_dampen: u8) -> Filters {
    let mut heard = Filters::default();
    heard.set_dampen(phrase_filters.dampen().max(own_dampen).into());
    heard
}

fn own_dampen(project: &Project, instrument: u8) -> u8 {
    match project.custom_instrument(instrument) {
        Some(CustomInstrument {
            sound: InstrumentSound::Waveform(wave),
            ..
        }) => wave.dampen,
        Some(CustomInstrument {
            sound: InstrumentSound::Sfx(sfx),
            ..
        }) => sfx.filters.dampen(),
        None => 0,
    }
}
