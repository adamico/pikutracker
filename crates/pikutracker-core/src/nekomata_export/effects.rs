use super::arpeggio::{self, ArpeggioNote, ArpeggioRun, ArpeggioStart, ArpeggioStep};
use super::filtered_instrument::FilteredInstrument;
use super::sample_kind::SampleKind;
use super::split::{LARGEST_DIGIT, Split};
use crate::project::{Phrase, Project, SEMITONES_PER_OCTAVE};
use crate::synth::{
    FX_DROP, FX_SLIDE, FX_VIBRATO, VIBRATO_SEMITONES, VIBRATO_STEPS, VIBRATO_TICKS_PER_STEP,
};
use std::collections::BTreeMap;

const BEND_UNITS_PER_SEMITONE: f64 = 16.0;
const LOWEST_BEND_IN_SEMITONES: f64 = -48.0;
const VIBRATO_DEPTH_UNITS_PER_SEMITONE: f32 = 8.0;
const VIBRATO_CYCLE_UNITS: f64 = 64.0;
const ARPEGGIO_UP_AND_DOWN: u8 = 2;
const UNHEARD_RATE_ERROR: f64 = 1.0 / 12.0;
pub(super) const LOST: f64 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Effect {
    Plain,
    Glide,
    Vibrato,
    Drop,
    StartsArpeggio(ArpeggioStart),
    ArpeggioGoesOn,
    ArpeggioNotes { starts_run: bool },
}

impl Effect {
    pub(super) const fn lets_hold(self, next: Self) -> bool {
        match self {
            Self::Vibrato => matches!(next, Self::Vibrato),
            Self::Drop => false,
            Self::StartsArpeggio(_) | Self::ArpeggioGoesOn => matches!(next, Self::ArpeggioGoesOn),
            Self::ArpeggioNotes { .. } => matches!(next, Self::ArpeggioNotes { starts_run: false }),
            Self::Plain | Self::Glide => {
                !matches!(next, Self::StartsArpeggio(_) | Self::ArpeggioNotes { .. })
            }
        }
    }

    pub(super) const fn goes_on_with_an_arpeggio(self) -> bool {
        matches!(
            self,
            Self::ArpeggioGoesOn | Self::ArpeggioNotes { starts_run: false }
        )
    }

    pub(super) fn note_commands(self, split: Split) -> [Option<String>; 2] {
        match self {
            Self::Glide => [Some(glide(split)), None],
            Self::StartsArpeggio(start) => [
                Some(format!("ARP{:02X}", start.arp)),
                Some(format!(
                    "ARC{ARPEGGIO_UP_AND_DOWN:X}{:X}",
                    digit(split.nekomata_ticks(start.ticks_per_pitch as f64))
                )),
            ],
            _ => [self.tie_command(split, 0), None],
        }
    }

    pub(super) fn tie_command(self, split: Split, part: usize) -> Option<String> {
        match self {
            Self::Vibrato => (part == 0).then(|| vibrato(split)),
            Self::Drop => drop(split, part),
            Self::Plain
            | Self::Glide
            | Self::StartsArpeggio(_)
            | Self::ArpeggioGoesOn
            | Self::ArpeggioNotes { .. } => None,
        }
    }

    pub(super) const fn changes_across_its_step(self) -> bool {
        matches!(self, Self::Drop)
    }

    pub(super) fn speed_at(self, progress: f64) -> f64 {
        match self {
            Self::Drop => 1.0 - progress,
            _ => 1.0,
        }
    }

    pub(super) fn timing_error(self, split: Split) -> f64 {
        match self {
            Self::Vibrato => heard_error(digit(vibrato_rate(split)), vibrato_rate(split)),
            _ => 0.0,
        }
    }
}

fn glide(split: Split) -> String {
    format!("PSL{:02X}", split.nekomata_ticks_per_step())
}

fn semitones_fallen_before(split: Split, part: usize) -> f64 {
    let left = 1.0 - split.progress_before(part);
    (f64::from(SEMITONES_PER_OCTAVE) * left.log2()).max(LOWEST_BEND_IN_SEMITONES)
}

fn bend_in(split: Split, part: usize) -> i8 {
    let units_per_semitone = BEND_UNITS_PER_SEMITONE / split.nekomata_ticks_per_part();
    let mut fallen = 0.0;
    let mut bend = 0;
    for part in 0..=part {
        let wanted = (semitones_fallen_before(split, part + 1) - fallen) * units_per_semitone;
        bend = wanted.round().clamp(f64::from(i8::MIN), 0.0) as i8;
        fallen += f64::from(bend) / units_per_semitone;
    }
    bend
}

fn drop(split: Split, part: usize) -> Option<String> {
    let bend = bend_in(split, part);
    (bend != 0).then(|| format!("PBN{:02X}", bend as u8))
}

fn digit(value: f64) -> u8 {
    value.round().clamp(1.0, f64::from(LARGEST_DIGIT)) as u8
}

fn heard_error(written: impl Into<f64>, wanted: f64) -> f64 {
    let error = (written.into() / wanted - 1.0).abs();
    if error > UNHEARD_RATE_ERROR {
        error
    } else {
        0.0
    }
}

fn vibrato_rate(split: Split) -> f64 {
    VIBRATO_CYCLE_UNITS / split.nekomata_ticks(VIBRATO_STEPS * VIBRATO_TICKS_PER_STEP)
}

fn vibrato(split: Split) -> String {
    let rate = digit(vibrato_rate(split));
    let depth = digit(f64::from(
        VIBRATO_SEMITONES * VIBRATO_DEPTH_UNITS_PER_SEMITONE,
    ));
    format!("PVB{rate:X}{depth:X}")
}

pub(super) struct Plan {
    effects: Vec<Effect>,
    arpeggio_steps: BTreeMap<usize, ArpeggioStep>,
    pub(super) lost_arpeggios: Vec<usize>,
    pub(super) timing_error: f64,
}

impl Plan {
    pub(super) fn of(project: &Project, phrase: &Phrase, split: Split) -> Self {
        let mut plan = Self {
            effects: (0..phrase.length())
                .map(|index| single_step_effect(project, phrase, index))
                .collect(),
            arpeggio_steps: BTreeMap::new(),
            lost_arpeggios: Vec::new(),
            timing_error: 0.0,
        };
        let heard_runs = arpeggio::runs(project, phrase).into_iter().filter(|run| {
            !matches!(
                kind_at(project, phrase, run.steps.start),
                Some(SampleKind::NoizNoise)
            )
        });
        for run in heard_runs {
            plan.add_arpeggio(phrase, split, &run);
        }
        let errors = plan.effects.iter().map(|effect| effect.timing_error(split));
        plan.timing_error = errors.fold(plan.timing_error, f64::max);
        plan
    }

    fn add_arpeggio(&mut self, phrase: &Phrase, split: Split, run: &ArpeggioRun) {
        if run.holds_one_pitch() {
            return;
        }
        if let Some(start) = run.one_arp(split) {
            self.effects[run.steps.clone()].fill(Effect::ArpeggioGoesOn);
            self.effects[run.steps.start] = Effect::StartsArpeggio(start);
            return;
        }
        let Some(steps) = run.notes(phrase, split) else {
            self.lost_arpeggios.push(run.steps.start);
            self.timing_error = self.timing_error.max(LOST);
            return;
        };
        self.timing_error = self.timing_error.max(run.timing_error(&steps));
        for (index, step) in run.steps.clone().zip(steps) {
            self.effects[index] = Effect::ArpeggioNotes {
                starts_run: step.starts_run,
            };
            self.arpeggio_steps.insert(index, step);
        }
    }

    pub(super) fn effects(&self) -> impl Iterator<Item = Effect> + '_ {
        self.effects.iter().copied()
    }

    pub(super) fn arpeggio_note(&self, index: usize, part: usize) -> Option<ArpeggioNote> {
        self.arpeggio_steps.get(&index)?.note_in(part)
    }

    pub(super) fn writes_arpeggio_notes(&self) -> bool {
        !self.arpeggio_steps.is_empty()
    }

    pub(super) fn effect(&self, index: usize) -> Effect {
        self.effects[index]
    }
}

fn kind_at<'a>(project: &'a Project, phrase: &Phrase, index: usize) -> Option<SampleKind<'a>> {
    FilteredInstrument::heard_at(project, phrase, index)?.sample_kind(project)
}

fn single_step_effect(project: &Project, phrase: &Phrase, index: usize) -> Effect {
    let Some(kind) = kind_at(project, phrase, index) else {
        return Effect::Plain;
    };
    let is_custom = matches!(
        kind,
        SampleKind::DrawnWave(_) | SampleKind::SfxInstrument(_)
    );
    match phrase.step(index).effect() {
        _ if matches!(kind, SampleKind::NoizNoise) => Effect::Plain,
        FX_SLIDE if kind.is_sliced() => Effect::Plain,
        FX_SLIDE => Effect::Glide,
        FX_VIBRATO => Effect::Vibrato,
        FX_DROP if !is_custom => Effect::Drop,
        _ => Effect::Plain,
    }
}
