use super::arpeggio::{self, ArpeggioNote, ArpeggioRun, ArpeggioStart, ArpeggioStep};
use super::filtered_instrument::FilteredInstrument;
use super::sample_kind::SampleKind;
use super::split::{LARGEST_DIGIT, Split};
use crate::project::{Phrase, Project, SEMITONES_PER_OCTAVE};
use crate::synth::{
    FX_DROP, FX_SLIDE, FX_VIBRATO, VIBRATO_SEMITONES, VIBRATO_STEPS, VIBRATO_TICKS_PER_STEP,
};
use std::collections::BTreeMap;

const BEND_UNITS_PER_SEMITONE: i32 = 16;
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
            _ => [self.tie_command(split), None],
        }
    }

    pub(super) fn tie_command(self, split: Split) -> Option<String> {
        match self {
            Self::Vibrato => Some(vibrato(split)),
            Self::Drop => Some(drop(split)),
            Self::Plain
            | Self::Glide
            | Self::StartsArpeggio(_)
            | Self::ArpeggioGoesOn
            | Self::ArpeggioNotes { .. } => None,
        }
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
            Self::Drop => heard_error(drop_bend(split).round(), drop_bend(split)),
            _ => 0.0,
        }
    }
}

fn glide(split: Split) -> String {
    format!("PSL{:02X}", split.nekomata_ticks_per_step())
}

fn drop_bend(split: Split) -> f64 {
    let ticks_to_halfway = f64::from(split.nekomata_ticks_per_step()) / 2.0;
    -f64::from(SEMITONES_PER_OCTAVE * BEND_UNITS_PER_SEMITONE) / ticks_to_halfway
}

fn drop(split: Split) -> String {
    format!("PBN{:02X}", drop_bend(split).round() as i8 as u8)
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

    pub(super) fn arpeggio_notes(&self, index: usize) -> impl Iterator<Item = ArpeggioNote> + '_ {
        let step = self.arpeggio_steps.get(&index);
        step.into_iter().flat_map(ArpeggioStep::notes)
    }

    pub(super) fn writes_arpeggio_notes(&self) -> bool {
        !self.arpeggio_steps.is_empty()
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
