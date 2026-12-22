use super::effects::{self, Effect};
use super::instruments;
use super::lua::Lua;
use crate::midi_import::MIDI_KEY_OF_PITCH_0;
use crate::player::built_in_note;
use crate::project::{MAX_VOLUME, NOTE_NAMES, Phrase, SEMITONES_PER_OCTAVE, Step};
use crate::synth::{FX_FADE_IN, FX_FADE_OUT, slides_down_to_silence};
use std::collections::BTreeSet;

const REST: &str = "-";
const TIE: &str = "&";
const EFFECT_COLUMN: &str = "cmd";
const SHAPE_COLUMN: &str = "cmd2";
const NOTE_NAME_PADDING: char = '-';
const OCTAVE_OF_MIDI_KEY_0: i32 = -1;

pub(super) struct WrittenPhrase {
    pub(super) lua: Lua,
    pub(super) instruments: BTreeSet<u8>,
}

fn note_name(pitch: u8) -> String {
    let key = i32::from(MIDI_KEY_OF_PITCH_0) + i32::from(pitch);
    let name = NOTE_NAMES[key.rem_euclid(SEMITONES_PER_OCTAVE) as usize]
        .trim_end_matches(NOTE_NAME_PADDING);
    let octave = key.div_euclid(SEMITONES_PER_OCTAVE) + OCTAVE_OF_MIDI_KEY_0;
    format!("{name}{octave}")
}

const LEVELS_PER_VOLUME: u8 = 2;
const FULL_LEVEL: u8 = MAX_VOLUME as u8 * LEVELS_PER_VOLUME;

fn volume(level: u8) -> Lua {
    Lua::Number(f64::from(level) / f64::from(FULL_LEVEL))
}

fn note_volume(level: u8) -> Option<Lua> {
    (level != FULL_LEVEL).then(|| volume(level))
}

fn level(step: Step) -> u8 {
    match step.effect() {
        FX_FADE_IN | FX_FADE_OUT => step.volume(),
        _ => step.volume() * LEVELS_PER_VOLUME,
    }
}

#[derive(Clone, Copy)]
struct Sounding {
    pitch: u8,
    instrument: u8,
    level: u8,
    effect: Effect,
}

impl Sounding {
    fn of(step: Step, previous: Option<Step>, effect: Effect) -> Option<Self> {
        let previous_volume = previous.map_or(0, Step::volume);
        let level = if slides_down_to_silence(built_in_note(step), f32::from(previous_volume)) {
            previous_volume * LEVELS_PER_VOLUME
        } else {
            level(step)
        };
        let pitch = match effect {
            Effect::StartsArpeggio(start) => start.pitch,
            _ => step.pitch(),
        };
        (level > 0).then_some(Self {
            pitch,
            instrument: step.instrument(),
            level,
            effect,
        })
    }

    fn holds(self, held: Self) -> bool {
        let same_note = self.pitch == held.pitch && self.instrument == held.instrument;
        held.effect.lets_hold(self.effect) && (same_note || self.effect == Effect::ArpeggioGoesOn)
    }
}

fn nekomata_step(token: Lua, extra: Vec<(&str, Option<Lua>)>) -> Lua {
    let extra: Vec<(&str, Lua)> = extra
        .into_iter()
        .filter_map(|(key, value)| Some((key, value?)))
        .collect();
    if extra.is_empty() {
        token
    } else {
        Lua::fields([("note", token)]).with_fields(extra)
    }
}

type NekomataStepParts<'a> = (Lua, Vec<(&'a str, Option<Lua>)>);

fn tie(sounding: Sounding, held: Sounding, speed: u8) -> NekomataStepParts<'static> {
    let changed = (sounding.level != held.level).then(|| volume(sounding.level));
    (
        Lua::text(TIE),
        vec![
            ("volume", changed),
            (
                EFFECT_COLUMN,
                sounding.effect.tie_command(speed).map(Lua::text),
            ),
        ],
    )
}

fn starting_instrument(phrase: &Phrase) -> u8 {
    (0..phrase.length())
        .map(|index| phrase.step(index))
        .find(|step| !step.is_silent())
        .unwrap_or_else(|| phrase.step(0))
        .instrument()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Ending {
    HopTo(usize),
    Silence,
}

impl Ending {
    pub(super) fn of(phrase: &Phrase) -> Self {
        phrase
            .phrase_loop()
            .map_or(Self::Silence, |steps| Self::HopTo(steps.start))
    }

    fn command(self) -> String {
        let to = match self {
            Self::HopTo(step) => step,
            Self::Silence => HOP_STOP,
        };
        format!("{HOP}{to:02X}")
    }
}

const HOP: &str = "HOP";
const HOP_STOP: usize = 0xFF;
const HOP_COLUMN: &str = "cmd3";

pub(super) fn phrase(
    phrase: &Phrase,
    length: usize,
    steps_per_beat: f64,
    ending: Ending,
) -> WrittenPhrase {
    let start = starting_instrument(phrase);
    let mut instruments = BTreeSet::from([start]);
    let mut playing = start;
    let mut held: Option<Sounding> = None;
    let last = length - 1;
    let speed = phrase.speed();
    let effects = effects::effects(phrase, length);
    let steps = (0..length)
        .map(|index| {
            let step = phrase.step(index);
            let previous_step = index.checked_sub(1).map(|previous| phrase.step(previous));
            let previous =
                std::mem::replace(&mut held, Sounding::of(step, previous_step, effects[index]));
            let (token, mut extra) = match held {
                None => (Lua::text(REST), Vec::new()),
                Some(sounding) => match previous.filter(|&previous| sounding.holds(previous)) {
                    Some(previous) => tie(sounding, previous, speed),
                    None => {
                        let changed = (sounding.instrument != playing).then(|| {
                            playing = sounding.instrument;
                            instruments.insert(playing);
                            Lua::text(instruments::key(playing))
                        });
                        let [effect, shape] = sounding
                            .effect
                            .note_commands(speed)
                            .map(|command| command.map(Lua::text));
                        (
                            Lua::text(note_name(sounding.pitch)),
                            vec![
                                ("volume", note_volume(sounding.level)),
                                ("instrument", changed),
                                (EFFECT_COLUMN, effect),
                                (SHAPE_COLUMN, shape),
                            ],
                        )
                    }
                },
            };
            extra.push((
                HOP_COLUMN,
                (index == last).then(|| Lua::text(ending.command())),
            ));
            nekomata_step(token, extra)
        })
        .collect();
    let lua = Lua::fields([
        ("steps_per_beat", Lua::Number(steps_per_beat)),
        ("instrument", Lua::text(instruments::key(start))),
        ("steps", Lua::list(steps)),
    ]);
    WrittenPhrase { lua, instruments }
}
