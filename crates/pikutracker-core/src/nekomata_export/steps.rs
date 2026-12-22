use super::instruments;
use super::lua::Lua;
use crate::midi_import::MIDI_KEY_OF_PITCH_0;
use crate::project::{MAX_VOLUME, NOTE_NAMES, Phrase, SEMITONES_PER_OCTAVE, Step};
use crate::synth::FX_SLIDE;
use std::collections::BTreeSet;

const REST: &str = "-";
const TIE: &str = "&";
const EFFECT_COLUMN: &str = "cmd";
const WHOLE_STEP_GLIDE: &str = "PSL06";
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

fn volume(volume: u8) -> Lua {
    Lua::Number(f64::from(volume) / f64::from(MAX_VOLUME))
}

fn note_volume(volume: u8) -> Option<Lua> {
    (i32::from(volume) != MAX_VOLUME).then(|| self::volume(volume))
}

#[derive(Clone, Copy)]
struct Sounding {
    pitch: u8,
    instrument: u8,
    volume: u8,
    glides: bool,
}

impl Sounding {
    fn of(step: Step, previous: Option<Step>) -> Option<Self> {
        let previous_volume = previous.map_or(0, Step::volume);
        let slides_down_to_silence =
            step.is_silent() && step.effect() == FX_SLIDE && previous_volume > 0;
        let volume = if slides_down_to_silence {
            previous_volume
        } else {
            step.volume()
        };
        (volume > 0).then_some(Self {
            pitch: step.pitch(),
            instrument: step.instrument(),
            volume,
            glides: slides_down_to_silence,
        })
    }

    fn effect_command(self) -> Option<Lua> {
        self.glides.then(|| Lua::text(WHOLE_STEP_GLIDE))
    }

    const fn holds(self, held: Self) -> bool {
        self.pitch == held.pitch && self.instrument == held.instrument
    }
}

fn step_table(token: Lua, extra: Vec<(&str, Option<Lua>)>) -> Lua {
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

type StepParts<'a> = (Lua, Vec<(&'a str, Option<Lua>)>);

fn tie(sounding: Sounding, held: Sounding) -> StepParts<'static> {
    let changed = (sounding.volume != held.volume).then(|| volume(sounding.volume));
    (Lua::text(TIE), vec![("volume", changed)])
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
    let steps = (0..length)
        .map(|index| {
            let step = phrase.step(index);
            let previous_step = index.checked_sub(1).map(|previous| phrase.step(previous));
            let previous = std::mem::replace(&mut held, Sounding::of(step, previous_step));
            let (token, mut extra) = match held {
                None => (Lua::text(REST), Vec::new()),
                Some(sounding) => match previous.filter(|&previous| sounding.holds(previous)) {
                    Some(previous) => tie(sounding, previous),
                    None => {
                        let changed = (sounding.instrument != playing).then(|| {
                            playing = sounding.instrument;
                            instruments.insert(playing);
                            Lua::text(instruments::key(playing))
                        });
                        (
                            Lua::text(note_name(sounding.pitch)),
                            vec![
                                ("volume", note_volume(sounding.volume)),
                                ("instrument", changed),
                                (EFFECT_COLUMN, sounding.effect_command()),
                            ],
                        )
                    }
                },
            };
            extra.push((
                HOP_COLUMN,
                (index == last).then(|| Lua::text(ending.command())),
            ));
            step_table(token, extra)
        })
        .collect();
    let lua = Lua::fields([
        ("steps_per_beat", Lua::Number(steps_per_beat)),
        ("instrument", Lua::text(instruments::key(start))),
        ("steps", Lua::list(steps)),
    ]);
    WrittenPhrase { lua, instruments }
}
