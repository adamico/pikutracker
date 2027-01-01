use super::arpeggio::ArpeggioNote;
use super::effects::{Effect, Plan};
use super::fade::Fade;
use super::filtered_instrument::FilteredInstrument;
use super::held_notes::{HeldNotes, Pass};
use super::instruments;
use super::levels::Levels;
use super::lua::Lua;
use super::slices::{Cue, SlicedProject};
use super::split::Split;
use crate::midi_import::MIDI_KEY_OF_PITCH_0;
use crate::player::built_in_note;
use crate::project::{Filters, MAX_VOLUME, NOTE_NAMES, Phrase, SEMITONES_PER_OCTAVE, Step};
use crate::synth::slides_down_to_silence;
use std::collections::BTreeSet;

const REST: &str = "-";
const TIE: &str = "&";
const EFFECT_COLUMN: &str = "cmd";
const SHAPE_COLUMN: &str = "cmd2";
const INSTRUMENT: &str = "instrument";
const JOINED: &str = "PSL01";
const NOTE_NAME_PADDING: char = '-';
const OCTAVE_OF_MIDI_KEY_0: i32 = -1;

pub(super) struct WrittenPhrase {
    pub(super) lua: Lua,
    pub(super) out_of_time: BTreeSet<usize>,
    pub(super) instruments: BTreeSet<FilteredInstrument>,
}

fn note_name(pitch: u8) -> String {
    let key = i32::from(MIDI_KEY_OF_PITCH_0) + i32::from(pitch);
    let name = NOTE_NAMES[key.rem_euclid(SEMITONES_PER_OCTAVE) as usize]
        .trim_end_matches(NOTE_NAME_PADDING);
    let octave = key.div_euclid(SEMITONES_PER_OCTAVE) + OCTAVE_OF_MIDI_KEY_0;
    format!("{name}{octave}")
}

const FULL_VOLUME: f64 = 1.0;

#[derive(Clone, Copy)]
struct Sounding {
    pitch: u8,
    instrument: u8,
    volume: u8,
    fade: Option<Fade>,
    effect: Effect,
}

impl Sounding {
    fn of(step: Step, previous: Option<Step>, effect: Effect) -> Option<Self> {
        let previous_volume = previous.map_or(0, Step::volume);
        let volume = if slides_down_to_silence(built_in_note(step), f32::from(previous_volume)) {
            previous_volume
        } else {
            step.volume()
        };
        let pitch = match effect {
            Effect::StartsArpeggio(start) => start.pitch,
            _ => step.pitch(),
        };
        (volume > 0).then_some(Self {
            pitch,
            instrument: step.instrument(),
            volume,
            fade: Fade::of(step),
            effect,
        })
    }

    fn volume_in(self, levels: Levels<'_>, split: Split, part: usize) -> f64 {
        let progress = split.mean_progress(part);
        let faded = self
            .fade
            .map_or(FULL_VOLUME, |fade| fade.volume_at(progress));
        let level = levels.volume(self.instrument, self.pitch, self.effect.speed_at(progress));
        f64::from(self.volume) / f64::from(MAX_VOLUME) * level * faded
    }

    fn holds(self, held: Self) -> bool {
        let same_note = self.pitch == held.pitch && self.instrument == held.instrument;
        held.effect.lets_hold(self.effect) && (same_note || self.effect.goes_on_with_an_arpeggio())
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

type NekomataStepParts = (Lua, Vec<(&'static str, Option<Lua>)>);

fn tie(volume: f64, held_volume: Option<f64>, command: Option<String>) -> NekomataStepParts {
    let changed = (held_volume != Some(volume)).then_some(Lua::Number(volume));
    (
        Lua::text(TIE),
        vec![("volume", changed), (EFFECT_COLUMN, command.map(Lua::text))],
    )
}

fn struck_note(
    sounding: Sounding,
    volume: f64,
    instrument: Option<Lua>,
    cue: Option<String>,
    split: Split,
) -> NekomataStepParts {
    let [command, shape] = sounding
        .effect
        .note_commands(split)
        .map(|command| command.map(Lua::text));
    (
        Lua::text(note_name(sounding.pitch)),
        vec![
            (
                "volume",
                (volume != FULL_VOLUME).then_some(Lua::Number(volume)),
            ),
            (INSTRUMENT, instrument),
            (EFFECT_COLUMN, command),
            (SHAPE_COLUMN, shape.or_else(|| cue.map(Lua::text))),
        ],
    )
}

fn heard_filters(phrase: &Phrase) -> Filters {
    let is_silent = (0..phrase.length()).all(|index| phrase.step(index).is_silent());
    if is_silent {
        Filters::default()
    } else {
        phrase.filters()
    }
}

fn arpeggio_note(
    pitch: u8,
    volume: f64,
    command: Option<String>,
    delay: Option<String>,
) -> NekomataStepParts {
    (
        Lua::text(note_name(pitch)),
        vec![
            (
                "volume",
                (volume != FULL_VOLUME).then_some(Lua::Number(volume)),
            ),
            (EFFECT_COLUMN, command.map(Lua::text)),
            (SHAPE_COLUMN, delay.map(Lua::text)),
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
    PlaysOnAfter(usize),
    Silence,
}

impl Ending {
    pub(super) fn of(phrase: &Phrase, split: Split) -> Self {
        phrase.phrase_loop().map_or(Self::Silence, |steps| {
            Self::HopTo(split.nekomata_steps(steps.start))
        })
    }

    pub(super) fn of_cut_copy(split: Split, whole_nekomata_steps: usize) -> (usize, Self) {
        if split.is_split() && whole_nekomata_steps < HOP_STOP {
            (
                whole_nekomata_steps + 1,
                Self::PlaysOnAfter(whole_nekomata_steps),
            )
        } else {
            (whole_nekomata_steps, Self::Silence)
        }
    }

    fn command(self, index: usize, last: usize) -> Option<String> {
        let to = match self {
            Self::PlaysOnAfter(next) if index + 1 == next => next,
            Self::HopTo(step) if index == last => step,
            _ if index == last => HOP_STOP,
            _ => return None,
        };
        Some(format!("{HOP}{to:02X}"))
    }
}

const HOP: &str = "HOP";
pub(super) const HOP_STOP: usize = 0xFF;
const HOP_COLUMN: &str = "cmd3";

struct WrittenPass {
    steps: Vec<NekomataStepParts>,
    out_of_time: BTreeSet<usize>,
    instruments: BTreeSet<FilteredInstrument>,
}

fn written_pass(
    sounds: SlicedProject<'_>,
    phrase: &Phrase,
    levels: Levels<'_>,
    split: Split,
    length: usize,
    ending: Ending,
    pass: Pass,
) -> WrittenPass {
    let project = sounds.project;
    let start = starting_instrument(phrase);
    let filters = heard_filters(phrase);
    let filtered = |instrument| FilteredInstrument::in_phrase(project, filters, instrument);
    let mut instruments = BTreeSet::from([filtered(start)]);
    let mut out_of_time = BTreeSet::new();
    let mut playing = start;
    let mut held: Option<Sounding> = None;
    let mut held_volume = None;
    let mut written: Vec<NekomataStepParts> = Vec::with_capacity(length);
    let steps_written = length.div_ceil(split.parts());
    let plan = Plan::of(project, phrase, split);
    let held_notes = HeldNotes::of(project, phrase, pass);
    for (index, effect) in plan.effects().take(steps_written).enumerate() {
        let step = phrase.step(index);
        let previous_step = index.checked_sub(1).map(|previous| phrase.step(previous));
        let previous = std::mem::replace(&mut held, Sounding::of(step, previous_step, effect));
        let first_note = plan.arpeggio_note(index, 0);
        if let Some(sounding) = &mut held {
            let goes_on_from = previous.filter(|_| effect.goes_on_with_an_arpeggio());
            sounding.pitch = first_note
                .map(|note| note.pitch)
                .or(goes_on_from.map(|previous| previous.pitch))
                .unwrap_or(sounding.pitch);
        }
        let Some(sounding) = &mut held else {
            written.extend((0..split.parts()).map(|_| (Lua::text(REST), Vec::new())));
            continue;
        };
        let volume = sounding.volume_in(levels, split, 0);
        let played = filtered(sounding.instrument).undampened();
        let instrument_ticks = held_notes.instrument_ticks_before(index);
        let cue_in_step = |ticks_into_step: f64| {
            let ticks = f64::from(instrument_ticks?) + ticks_into_step;
            Some(sounds.slices.filled_for(played).cue_after(ticks))
        };
        let plays_out_of_time = plan
            .arpeggio_notes(index)
            .filter_map(|note| cue_in_step(note.ticks_into_its_step(split)))
            .any(|cue| cue.is_misplaced);
        if plays_out_of_time {
            out_of_time.insert(index);
        }
        let written_arpeggio_note = |note: ArpeggioNote, volume| {
            let command = cue_in_step(note.ticks_into_its_step(split))
                .map_or_else(|| Some(JOINED.to_owned()), Cue::command);
            arpeggio_note(note.pitch, volume, command, note.delay_command())
        };
        let starts_its_slice = instrument_ticks == Some(0) && !effect.goes_on_with_an_arpeggio();
        if !starts_its_slice && previous.is_some_and(|previous| sounding.holds(previous)) {
            let is_repeated_after_a_split_step =
                split.is_split() && ending == Ending::HopTo(written.len());
            written.push(first_note.map_or_else(
                || {
                    tie(
                        volume,
                        held_volume.filter(|_| !is_repeated_after_a_split_step),
                        effect.tie_command(split),
                    )
                },
                |note| written_arpeggio_note(note, volume),
            ));
        } else {
            let changed = (sounding.instrument != playing).then(|| {
                playing = sounding.instrument;
                instruments.insert(filtered(playing));
                Lua::text(instruments::key(filtered(playing)))
            });
            let cue = cue_in_step(0.0);
            if cue.is_some_and(|cue| cue.is_misplaced) {
                out_of_time.insert(index);
            }
            let cue = cue.and_then(Cue::command);
            written.push(struck_note(*sounding, volume, changed, cue, split));
        }
        held_volume = Some(volume);
        for part in 1..split.parts() {
            let note = plan.arpeggio_note(index, part);
            sounding.pitch = note.map_or(sounding.pitch, |note| note.pitch);
            let volume = sounding.volume_in(levels, split, part);
            written.push(note.map_or_else(
                || tie(volume, held_volume, None),
                |note| written_arpeggio_note(note, volume),
            ));
            held_volume = Some(volume);
        }
    }
    written.truncate(length);
    WrittenPass {
        steps: written,
        out_of_time,
        instruments,
    }
}

fn steps_only_repeats_play(
    first: &WrittenPass,
    repeat: &WrittenPass,
    loop_start: usize,
) -> Vec<NekomataStepParts> {
    let last = (loop_start..first.steps.len())
        .rev()
        .find(|&index| first.steps[index] != repeat.steps[index]);
    last.map_or_else(Vec::new, |last| repeat.steps[loop_start..=last].to_vec())
}

fn with_ending(written: Vec<NekomataStepParts>, ending: Ending) -> Vec<Lua> {
    let last = written.len().saturating_sub(1);
    written
        .into_iter()
        .enumerate()
        .map(|(index, (token, mut extra))| {
            extra.push((HOP_COLUMN, ending.command(index, last).map(Lua::text)));
            nekomata_step(token, extra)
        })
        .collect()
}

fn looping_steps(
    first: WrittenPass,
    repeat: &WrittenPass,
    loop_start: usize,
    instrument_at_the_loop_start: FilteredInstrument,
) -> Vec<Lua> {
    let mut repeated = steps_only_repeats_play(&first, repeat, loop_start);
    let Some((_, extra)) = repeated.first_mut() else {
        return with_ending(first.steps, Ending::HopTo(loop_start));
    };
    let named = Lua::text(instruments::key(instrument_at_the_loop_start));
    extra.retain(|(key, _)| *key != INSTRUMENT);
    extra.push((INSTRUMENT, Some(named)));
    let after_repeated = loop_start + repeated.len();
    let end = first.steps.len();
    let mut steps = with_ending(first.steps, Ending::HopTo(end));
    steps.extend(with_ending(repeated, Ending::HopTo(after_repeated)));
    steps
}

pub(super) fn phrase(
    sounds: SlicedProject<'_>,
    phrase: &Phrase,
    levels: Levels<'_>,
    split: Split,
    length: usize,
    steps_per_beat: f64,
    ending: Ending,
) -> WrittenPhrase {
    let pass = |pass| written_pass(sounds, phrase, levels, split, length, ending, pass);
    let first = pass(Pass::First);
    let instruments = first.instruments.clone();
    let mut out_of_time = first.out_of_time.clone();
    let filtered = |instrument| {
        FilteredInstrument::in_phrase(sounds.project, heard_filters(phrase), instrument)
    };
    let steps = match (ending, phrase.phrase_loop()) {
        (Ending::HopTo(loop_start), Some(repeats)) => {
            let instrument = filtered(phrase.step(repeats.start).instrument());
            let repeat = pass(Pass::Repeat);
            out_of_time.extend(&repeat.out_of_time);
            looping_steps(first, &repeat, loop_start, instrument)
        }
        _ => with_ending(first.steps, ending),
    };
    let start = filtered(starting_instrument(phrase));
    let lua = Lua::fields([
        ("steps_per_beat", Lua::Number(steps_per_beat)),
        ("instrument", Lua::text(instruments::key(start))),
        ("steps", Lua::list(steps)),
    ]);
    WrittenPhrase {
        lua,
        out_of_time,
        instruments,
    }
}
