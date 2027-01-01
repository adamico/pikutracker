use super::effects::{Effect, Plan};
use super::fade::Fade;
use super::filtered_instrument::FilteredInstrument;
use super::held_notes::{HeldNotes, Pass};
use super::instruments;
use super::levels::Levels;
use super::lua::Lua;
use super::played::{self, first_instrument_heard};
use super::slices::{Cue, FilledSlices, SlicedProject, Slices};
use super::split::Split;
use crate::midi_import::MIDI_KEY_OF_PITCH_0;
use crate::player::built_in_note;
use crate::project::{MAX_VOLUME, NOTE_NAMES, Phrase, Project, SEMITONES_PER_OCTAVE, Step};
use crate::synth::slides_down_to_silence;
use std::collections::BTreeSet;
use std::ops::Range;

const REST: &str = "-";
const TIE: &str = "&";
const COMMAND_COLUMNS: [&str; 3] = ["cmd", "cmd2", "cmd3"];
const INSTRUMENT: &str = "instrument";
const JOINED: &str = "PSL01";
const NOTE_NAME_PADDING: char = '-';
const OCTAVE_OF_MIDI_KEY_0: i32 = -1;

#[derive(Clone, Copy)]
pub(super) struct PhraseWriting<'a> {
    pub(super) sounds: SlicedProject<'a>,
    pub(super) phrase: &'a Phrase,
    pub(super) levels: Levels<'a>,
    pub(super) split: Split,
    pub(super) length: usize,
    pub(super) ending: Ending,
}

pub(super) struct WrittenPhrase {
    instrument: FilteredInstrument,
    steps: Vec<NekomataStep>,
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
    fn of(step: Step, previous_volume: u8, effect: Effect) -> Option<Self> {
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
const HOP_COLUMN: usize = 2;

#[derive(Clone, Debug, PartialEq)]
struct NekomataStep {
    note: String,
    volume: f64,
    names_volume: bool,
    instrument: Option<FilteredInstrument>,
    commands: [Option<String>; COMMAND_COLUMNS.len()],
}

impl NekomataStep {
    fn rest() -> Self {
        Self {
            note: REST.to_owned(),
            volume: 0.0,
            names_volume: false,
            instrument: None,
            commands: Default::default(),
        }
    }

    fn tie(volume: f64, held_volume: Option<f64>, command: Option<String>) -> Self {
        Self {
            note: TIE.to_owned(),
            volume,
            names_volume: held_volume != Some(volume),
            instrument: None,
            commands: [command, None, None],
        }
    }

    fn note(pitch: u8, volume: f64, [command, shape]: [Option<String>; 2]) -> Self {
        Self {
            note: note_name(pitch),
            volume,
            names_volume: volume != FULL_VOLUME,
            instrument: None,
            commands: [command, shape, None],
        }
    }

    fn share_a_named_volume(&mut self, other: &mut Self) {
        if self.note == TIE && other.note == TIE && self.volume == other.volume {
            let either_names_it = self.names_volume || other.names_volume;
            self.names_volume = either_names_it;
            other.names_volume = either_names_it;
        }
    }

    fn lua(self) -> Lua {
        let volume = self.names_volume.then_some(Lua::Number(self.volume));
        let instrument = self
            .instrument
            .map(|named| Lua::text(instruments::key(named)));
        let commands = COMMAND_COLUMNS
            .into_iter()
            .zip(self.commands.map(|command| command.map(Lua::text)));
        let fields: Vec<(&str, Lua)> = [("volume", volume), (INSTRUMENT, instrument)]
            .into_iter()
            .chain(commands)
            .filter_map(|(key, value)| Some((key, value?)))
            .collect();
        let note = Lua::text(self.note);
        if fields.is_empty() {
            note
        } else {
            Lua::fields([("note", note)]).with_fields(fields)
        }
    }
}

fn with_ending(mut steps: Vec<NekomataStep>, ending: Ending) -> Vec<NekomataStep> {
    let last = steps.len().saturating_sub(1);
    for (index, step) in steps.iter_mut().enumerate() {
        step.commands[HOP_COLUMN] = ending.command(index, last);
    }
    steps
}

#[derive(Clone, Copy)]
struct LoopStart {
    playing: FilteredInstrument,
    is_struck: bool,
}

struct PassWriter<'a> {
    writing: PhraseWriting<'a>,
    pass: Pass,
    plan: Plan,
    held_notes: HeldNotes<'a>,
    playing: FilteredInstrument,
    held: Option<Sounding>,
    held_volume: Option<f64>,
    loop_start: Option<LoopStart>,
    steps: Vec<NekomataStep>,
    out_of_time: BTreeSet<usize>,
    instruments: BTreeSet<FilteredInstrument>,
}

impl<'a> PassWriter<'a> {
    fn first(writing: PhraseWriting<'a>) -> Self {
        let playing = writing.starting_instrument();
        Self {
            writing,
            pass: Pass::First,
            plan: Plan::of(writing.sounds.project, writing.phrase, writing.split),
            held_notes: HeldNotes::of(writing.sounds.project, writing.phrase, Pass::First),
            playing,
            held: None,
            held_volume: None,
            loop_start: None,
            steps: Vec::new(),
            out_of_time: BTreeSet::new(),
            instruments: BTreeSet::from([playing]),
        }
    }

    fn repeat_after(first: &Self, loop_start: LoopStart) -> Self {
        Self {
            pass: Pass::Repeat,
            held_notes: HeldNotes::of(
                first.writing.sounds.project,
                first.writing.phrase,
                Pass::Repeat,
            ),
            playing: loop_start.playing,
            held: first.held,
            held_volume: first.held_volume,
            loop_start: Some(loop_start),
            ..Self::first(first.writing)
        }
    }

    fn write(mut self, steps: Range<usize>) -> Self {
        for index in steps {
            self.write_step(index);
        }
        self
    }

    fn sounding_at(&self, index: usize, previous: Option<Sounding>) -> Option<Sounding> {
        let PhraseWriting { sounds, phrase, .. } = self.writing;
        let effect = self.plan.effect(index);
        FilteredInstrument::heard_at(sounds.project, phrase, index)?;
        let previous_volume = self.pass.volume_before(phrase, index);
        let mut sounding = Sounding::of(phrase.step(index), previous_volume, effect)?;
        if let Some(previous) = previous.filter(|_| effect.goes_on_with_an_arpeggio()) {
            sounding.pitch = previous.pitch;
        }
        Some(sounding)
    }

    fn write_step(&mut self, index: usize) {
        let PhraseWriting { split, levels, .. } = self.writing;
        let previous = self.held.take();
        let Some(mut sounding) = self.sounding_at(index, previous) else {
            self.steps
                .extend(std::iter::repeat_n(NekomataStep::rest(), split.parts()));
            self.remember_loop_start(index, self.playing, false);
            return;
        };
        let playing_before = self.playing;
        let place = self.place_in_slice(index);
        let is_struck = self.strikes(index, previous, sounding);
        for part in 0..split.parts() {
            let note = self.plan.arpeggio_note(index, part);
            sounding.pitch = note.map_or(sounding.pitch, |note| note.pitch);
            let volume = sounding.volume_in(levels, split, part);
            let places = note
                .map(|note| note.ticks_into_its_step(split))
                .or((is_struck && part == 0).then_some(0.0))
                .and_then(|ticks| Some(place.as_ref()?.after(ticks)));
            if places.is_some_and(|place| place.is_misplaced) {
                self.out_of_time.insert(index);
            }
            let step = match note {
                _ if is_struck && part == 0 => self.struck(sounding, volume, places),
                Some(note) => {
                    let command = places.map_or_else(|| Some(JOINED.to_owned()), Cue::command);
                    NekomataStep::note(note.pitch, volume, [command, note.delay_command()])
                }
                None => {
                    let command = (part == 0)
                        .then(|| sounding.effect.tie_command(split))
                        .flatten();
                    NekomataStep::tie(volume, self.held_volume, command)
                }
            };
            self.steps.push(step);
            self.held_volume = Some(volume);
        }
        self.held = Some(sounding);
        self.remember_loop_start(index, playing_before, is_struck);
    }

    fn remember_loop_start(&mut self, index: usize, playing: FilteredInstrument, is_struck: bool) {
        let repeats = self.writing.phrase.phrase_loop();
        if self.pass == Pass::First && repeats.is_some_and(|steps| steps.start == index) {
            self.loop_start = Some(LoopStart { playing, is_struck });
        }
    }

    fn place_in_slice(&self, index: usize) -> Option<PlaceInSlice> {
        let PhraseWriting { sounds, phrase, .. } = self.writing;
        let instrument_ticks = self.held_notes.instrument_ticks_before(index)?;
        let played = FilteredInstrument::heard_at(sounds.project, phrase, index)?;
        Some(PlaceInSlice {
            instrument_ticks,
            slices: sounds.slices.filled_for(played.undampened()),
        })
    }

    fn strikes(&self, index: usize, previous: Option<Sounding>, sounding: Sounding) -> bool {
        let goes_on = sounding.effect.goes_on_with_an_arpeggio();
        let starts_its_slice =
            self.held_notes.instrument_ticks_before(index) == Some(0) && !goes_on;
        let starts_each_repeat = self.pass.repeats_from(self.writing.phrase, index)
            && self.loop_start.is_some_and(|start| start.is_struck);
        starts_its_slice
            || starts_each_repeat
            || !previous.is_some_and(|previous| sounding.holds(previous))
    }

    fn struck(&mut self, sounding: Sounding, volume: f64, place: Option<Cue>) -> NekomataStep {
        let PhraseWriting {
            sounds,
            phrase,
            split,
            ..
        } = self.writing;
        let named =
            FilteredInstrument::in_phrase(sounds.project, phrase.filters(), sounding.instrument);
        let is_new = named != self.playing;
        self.playing = named;
        self.instruments.insert(named);
        let [command, shape] = sounding.effect.note_commands(split);
        let shape = shape.or_else(|| place.and_then(Cue::command));
        NekomataStep {
            instrument: is_new.then_some(named),
            ..NekomataStep::note(sounding.pitch, volume, [command, shape])
        }
    }
}

struct PlaceInSlice {
    instrument_ticks: u32,
    slices: FilledSlices,
}

impl PlaceInSlice {
    fn after(&self, ticks_into_its_step: f64) -> Cue {
        let ticks = f64::from(self.instrument_ticks) + ticks_into_its_step;
        self.slices.cue_after(ticks)
    }
}

pub(super) fn repeats_differ(project: &Project, phrase: &Phrase, split: Split) -> bool {
    let writing = PhraseWriting {
        sounds: SlicedProject {
            project,
            slices: &Slices::default(),
            spare_instrument: played::spare_instrument(project, &[]),
        },
        phrase,
        levels: Levels::at_transpose(project, phrase, 0),
        split,
        length: split.nekomata_steps(phrase.length()),
        ending: Ending::of(phrase, split),
    };
    phrase.phrase_loop().is_some_and(|repeats| {
        !writing
            .both_passes(repeats)
            .steps_only_repeats_play
            .is_empty()
    })
}

struct BothPasses<'a> {
    first: PassWriter<'a>,
    steps_only_repeats_play: Vec<NekomataStep>,
}

impl<'a> PhraseWriting<'a> {
    fn starting_instrument(self) -> FilteredInstrument {
        first_instrument_heard(self.sounds.project, self.phrase, self.steps_written())
            .unwrap_or(self.sounds.spare_instrument)
    }

    fn steps_written(self) -> usize {
        self.length.div_ceil(self.split.parts())
    }

    fn both_passes(self, repeats: Range<usize>) -> BothPasses<'a> {
        let mut first = PassWriter::first(self).write(0..self.steps_written());
        let Some(loop_start) = first.loop_start else {
            return BothPasses {
                first,
                steps_only_repeats_play: Vec::new(),
            };
        };
        let before_the_loop = self.split.nekomata_steps(repeats.start);
        let mut repeat = PassWriter::repeat_after(&first, loop_start).write(repeats);
        first.steps[before_the_loop].share_a_named_volume(&mut repeat.steps[0]);
        let differing = first.steps[before_the_loop..]
            .iter()
            .zip(&repeat.steps)
            .rposition(|(first, repeat)| first != repeat)
            .map_or(0, |last| last + 1);
        repeat.steps.truncate(differing);
        if let Some(step) = repeat.steps.first_mut() {
            step.instrument.get_or_insert(loop_start.playing);
        }
        first.out_of_time.extend(repeat.out_of_time);
        first.instruments.extend(repeat.instruments);
        BothPasses {
            first,
            steps_only_repeats_play: repeat.steps,
        }
    }

    pub(super) fn written(self) -> WrittenPhrase {
        let (pass, steps) = match (self.ending, self.phrase.phrase_loop()) {
            (Ending::HopTo(loop_start), Some(repeats)) => {
                let BothPasses {
                    mut first,
                    steps_only_repeats_play: repeated,
                } = self.both_passes(repeats);
                let steps = std::mem::take(&mut first.steps);
                (first, looping_steps(steps, repeated, loop_start))
            }
            _ => {
                let mut pass = PassWriter::first(self).write(0..self.steps_written());
                let mut steps = std::mem::take(&mut pass.steps);
                steps.truncate(self.length);
                (pass, with_ending(steps, self.ending))
            }
        };
        WrittenPhrase {
            instrument: self.starting_instrument(),
            steps,
            out_of_time: pass.out_of_time,
            instruments: pass.instruments,
        }
    }
}

fn looping_steps(
    first: Vec<NekomataStep>,
    repeated: Vec<NekomataStep>,
    loop_start: usize,
) -> Vec<NekomataStep> {
    if repeated.is_empty() {
        return with_ending(first, Ending::HopTo(loop_start));
    }
    let after_repeated = loop_start + repeated.len();
    let end = first.len();
    let mut steps = with_ending(first, Ending::HopTo(end));
    steps.extend(with_ending(repeated, Ending::HopTo(after_repeated)));
    steps
}

impl WrittenPhrase {
    pub(super) fn lua(self, steps_per_beat: f64) -> Lua {
        Lua::fields([
            ("steps_per_beat", Lua::Number(steps_per_beat)),
            (INSTRUMENT, Lua::text(instruments::key(self.instrument))),
            (
                "steps",
                Lua::list(self.steps.into_iter().map(NekomataStep::lua).collect()),
            ),
        ])
    }
}
