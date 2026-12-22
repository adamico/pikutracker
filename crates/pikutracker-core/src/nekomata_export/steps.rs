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

pub(super) fn phrase(phrase: &Phrase, steps_per_beat: f64) -> WrittenPhrase {
    let start = starting_instrument(phrase);
    let mut instruments = BTreeSet::from([start]);
    let mut playing = start;
    let steps = (0..phrase.length())
        .map(|index| {
            let step = phrase.step(index);
            if step.is_silent() {
                return Lua::text(REST);
            }
            let changed = (step.instrument() != playing).then(|| {
                playing = step.instrument();
                instruments.insert(playing);
                Lua::text(instruments::key(playing))
            });
            let note = Lua::text(note_name(step.pitch()));
            let extra: Vec<(&str, Lua)> = [("volume", step_volume(step)), ("instrument", changed)]
                .into_iter()
                .filter_map(|(key, value)| Some((key, value?)))
                .collect();
            if extra.is_empty() {
                note
            } else {
                Lua::fields([("note", note)]).with_fields(extra)
            }
        })
        .collect();
    let lua = Lua::fields([
        ("steps_per_beat", Lua::Number(steps_per_beat)),
        ("instrument", Lua::text(instruments::key(start))),
        ("steps", Lua::list(steps)),
    ]);
    WrittenPhrase { lua, instruments }
}
