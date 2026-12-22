use super::instruments::is_custom;
use crate::project::{ARPEGGIO_GROUP, Phrase, SEMITONES_PER_OCTAVE, Step, arpeggio_group_start};
use crate::synth::{
    FX_DROP, FX_SLIDE, FX_VIBRATO, VIBRATO_SEMITONES, VIBRATO_STEPS, VIBRATO_TICKS_PER_STEP,
    arpeggio_ticks_per_pitch,
};

const TICKS_PER_NEKOMATA_STEP: u8 = 6;
const LARGEST_DIGIT: u8 = 0xF;
const BEND_UNITS_PER_SEMITONE: i32 = 16;
const VIBRATO_DEPTH_UNITS_PER_SEMITONE: f32 = 8.0;
const VIBRATO_CYCLE_UNITS: f64 = 64.0;
const ARPEGGIO_UP_AND_DOWN: u8 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ArpeggioStart {
    pub(super) pitch: u8,
    arp: u8,
    arc: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Effect {
    Plain,
    Glide,
    Vibrato,
    Drop,
    StartsArpeggio(ArpeggioStart),
    ArpeggioGoesOn,
}

impl Effect {
    pub(super) const fn lets_hold(self, next: Self) -> bool {
        match self {
            Self::Vibrato => matches!(next, Self::Vibrato),
            Self::Drop => false,
            Self::StartsArpeggio(_) | Self::ArpeggioGoesOn => matches!(next, Self::ArpeggioGoesOn),
            Self::Plain | Self::Glide => !matches!(next, Self::StartsArpeggio(_)),
        }
    }

    pub(super) fn note_commands(self, speed: u8) -> [Option<String>; 2] {
        match self {
            Self::Glide => [Some(glide()), None],
            Self::StartsArpeggio(start) => [
                Some(format!("ARP{:02X}", start.arp)),
                Some(format!("ARC{:02X}", start.arc)),
            ],
            _ => [self.tie_command(speed), None],
        }
    }

    pub(super) fn tie_command(self, speed: u8) -> Option<String> {
        match self {
            Self::Vibrato => Some(vibrato(speed)),
            Self::Drop => Some(drop()),
            Self::Plain | Self::Glide | Self::StartsArpeggio(_) | Self::ArpeggioGoesOn => None,
        }
    }
}

fn glide() -> String {
    format!("PSL{TICKS_PER_NEKOMATA_STEP:02X}")
}

fn drop() -> String {
    let ticks_to_halfway = i32::from(TICKS_PER_NEKOMATA_STEP / 2);
    let bend = -SEMITONES_PER_OCTAVE * BEND_UNITS_PER_SEMITONE / ticks_to_halfway;
    format!("PBN{:02X}", bend as i8 as u8)
}

fn digit(value: f64) -> u8 {
    value.round().clamp(1.0, f64::from(LARGEST_DIGIT)) as u8
}

fn vibrato(speed: u8) -> String {
    let cycle_ticks = VIBRATO_STEPS * VIBRATO_TICKS_PER_STEP;
    let cycle_steps = cycle_ticks / f64::from(speed);
    let rate = digit(VIBRATO_CYCLE_UNITS / (cycle_steps * f64::from(TICKS_PER_NEKOMATA_STEP)));
    let depth = digit(f64::from(
        VIBRATO_SEMITONES * VIBRATO_DEPTH_UNITS_PER_SEMITONE,
    ));
    format!("PVB{rate:X}{depth:X}")
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct ArpeggioKey {
    effect: u8,
    instrument: u8,
    cycle: [u8; ARPEGGIO_GROUP],
}

fn arpeggio_key(phrase: &Phrase, index: usize) -> Option<ArpeggioKey> {
    let step = phrase.step(index);
    let group = arpeggio_group_start(index);
    step.plays_arpeggio().then(|| ArpeggioKey {
        effect: step.effect(),
        instrument: step.instrument(),
        cycle: std::array::from_fn(|offset| phrase.step(group + offset).pitch()),
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Verdict {
    Fits,
    Holds,
    Lost,
}

fn arpeggio_start(phrase: &Phrase, index: usize, key: ArpeggioKey) -> Option<ArpeggioStart> {
    let speed = usize::from(phrase.speed().max(1));
    let ticks_per_pitch = arpeggio_ticks_per_pitch(key.effect, i32::from(phrase.speed()).max(1));
    let phase = index * speed / ticks_per_pitch;
    let heard: [u8; ARPEGGIO_GROUP] =
        std::array::from_fn(|offset| key.cycle[(phase + offset) % ARPEGGIO_GROUP]);
    let [base, up, top, back] = heard;
    let above = |pitch: u8| {
        pitch
            .checked_sub(base)
            .filter(|&interval| interval <= LARGEST_DIGIT)
    };
    if back != heard[1] {
        return None;
    }
    let (up, top) = (above(up)?, above(top)?);
    let ticks = (usize::from(TICKS_PER_NEKOMATA_STEP) * ticks_per_pitch) as f64 / speed as f64;
    Some(ArpeggioStart {
        pitch: base,
        arp: (up << 4) | top,
        arc: (ARPEGGIO_UP_AND_DOWN << 4) | digit(ticks),
    })
}

fn verdict(start: Option<ArpeggioStart>, key: ArpeggioKey) -> Verdict {
    if key.cycle.iter().all(|&pitch| pitch == key.cycle[0]) {
        Verdict::Holds
    } else if start.is_some() {
        Verdict::Fits
    } else {
        Verdict::Lost
    }
}

struct Planned {
    effects: Vec<Effect>,
    lost_arpeggios: Vec<usize>,
}

fn plan(phrase: &Phrase, length: usize) -> Planned {
    let mut effects = Vec::with_capacity(length);
    let mut lost_arpeggios = Vec::new();
    let mut run: Option<(ArpeggioKey, Verdict)> = None;
    for index in 0..length {
        let step = phrase.step(index);
        let key = arpeggio_key(phrase, index);
        let effect = match key {
            Some(key) => match run.filter(|&(running, _)| running == key) {
                Some((_, Verdict::Fits)) => Effect::ArpeggioGoesOn,
                Some(_) => Effect::Plain,
                None => {
                    let start = arpeggio_start(phrase, index, key);
                    let verdict = verdict(start, key);
                    run = Some((key, verdict));
                    match (verdict, start) {
                        (Verdict::Fits, Some(start)) => Effect::StartsArpeggio(start),
                        (Verdict::Lost, _) => {
                            lost_arpeggios.push(index);
                            Effect::Plain
                        }
                        _ => Effect::Plain,
                    }
                }
            },
            None => single_step_effect(step),
        };
        if key.is_none() {
            run = None;
        }
        effects.push(effect);
    }
    Planned {
        effects,
        lost_arpeggios,
    }
}

fn single_step_effect(step: Step) -> Effect {
    match step.effect() {
        FX_SLIDE => Effect::Glide,
        FX_VIBRATO => Effect::Vibrato,
        FX_DROP if !is_custom(step.instrument()) => Effect::Drop,
        _ => Effect::Plain,
    }
}

pub(super) fn effects(phrase: &Phrase, length: usize) -> Vec<Effect> {
    plan(phrase, length).effects
}

pub(super) fn lost_arpeggios(phrase: &Phrase) -> Vec<usize> {
    plan(phrase, phrase.length()).lost_arpeggios
}

pub(super) fn arpeggio_lost_on_repeats(phrase: &Phrase) -> Option<usize> {
    let repeats = phrase.phrase_loop()?;
    let effects = plan(phrase, repeats.end).effects;
    let carried_over = effects[repeats.clone()]
        .iter()
        .all(|&effect| effect == Effect::ArpeggioGoesOn);
    let key = arpeggio_key(phrase, repeats.start)?;
    let in_phase = carried_over && repeats_in_phase(phrase, key, repeats.len());
    (effects[repeats.start] == Effect::ArpeggioGoesOn && !in_phase).then_some(repeats.start)
}

fn repeats_in_phase(phrase: &Phrase, key: ArpeggioKey, loop_steps: usize) -> bool {
    let speed = usize::from(phrase.speed().max(1));
    let ticks_per_pitch = arpeggio_ticks_per_pitch(key.effect, i32::from(phrase.speed()).max(1));
    let nekomata_ticks_per_pitch = usize::from(TICKS_PER_NEKOMATA_STEP) * ticks_per_pitch;
    let exact_rate = nekomata_ticks_per_pitch.is_multiple_of(speed)
        && nekomata_ticks_per_pitch / speed <= usize::from(LARGEST_DIGIT);
    exact_rate && (loop_steps * speed).is_multiple_of(ARPEGGIO_GROUP * ticks_per_pitch)
}
