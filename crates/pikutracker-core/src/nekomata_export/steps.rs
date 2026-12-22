use super::instruments;
use super::lua::Lua;
use crate::midi_import::MIDI_KEY_OF_PITCH_0;
use crate::project::{MAX_VOLUME, NOTE_NAMES, Phrase, SEMITONES_PER_OCTAVE, Step};
use std::collections::BTreeSet;

const REST: &str = "-";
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

fn step_volume(step: Step) -> Option<Lua> {
    let full = i32::from(step.volume()) == MAX_VOLUME;
    (!full).then(|| Lua::Number(f64::from(step.volume()) / f64::from(MAX_VOLUME)))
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

fn step_lua(note: Lua, fields: Vec<(&str, Lua)>) -> Lua {
    if fields.is_empty() {
        note
    } else {
        Lua::fields([("note", note)]).with_fields(fields)
    }
}

pub(super) fn phrase(
    phrase: &Phrase,
    length: usize,
    steps_per_beat: f64,
    ending: Ending,
) -> WrittenPhrase {
    let start = starting_instrument(phrase);
    let mut instruments = BTreeSet::from([start]);
    let mut playing = start;
    let last = length - 1;
    let steps = (0..length)
        .map(|index| {
            let step = phrase.step(index);
            let hop = (index == last).then(|| Lua::text(ending.command()));
            if step.is_silent() {
                let fields = hop.map(|hop| (HOP_COLUMN, hop)).into_iter().collect();
                return step_lua(Lua::text(REST), fields);
            }
            let changed = (step.instrument() != playing).then(|| {
                playing = step.instrument();
                instruments.insert(playing);
                Lua::text(instruments::key(playing))
            });
            let note = Lua::text(note_name(step.pitch()));
            let fields: Vec<(&str, Lua)> = [
                ("volume", step_volume(step)),
                ("instrument", changed),
                (HOP_COLUMN, hop),
            ]
            .into_iter()
            .filter_map(|(key, value)| Some((key, value?)))
            .collect();
            step_lua(note, fields)
        })
        .collect();
    let lua = Lua::fields([
        ("steps_per_beat", Lua::Number(steps_per_beat)),
        ("instrument", Lua::text(instruments::key(start))),
        ("steps", Lua::list(steps)),
    ]);
    WrittenPhrase { lua, instruments }
}
