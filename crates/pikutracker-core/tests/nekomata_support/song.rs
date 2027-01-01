use super::PICO8_TICKS_PER_SECOND;
use super::plain_data::{self, Table, Value};
use std::collections::BTreeMap;

const SONG_KEYS: [&str; 5] = ["bpm", "instruments", "phrases", "chains", "rows"];
const PHRASE_KEYS: [&str; 3] = ["steps_per_beat", "instrument", "steps"];
const STEP_KEYS: [&str; 6] = ["note", "volume", "cmd", "cmd2", "cmd3", "instrument"];
const COMMAND_KEYS: [&str; 3] = ["cmd", "cmd2", "cmd3"];
const NOTE_ONLY_COMMANDS: [&str; 4] = ["RET", "CHA", "PIT", "PSL"];
const NOTE_OR_TIE_COMMANDS: [&str; 6] = ["ARP", "ARC", "OFF", "PBN", "PVB", "PVX"];
const ENTRY_KEYS: [&str; 2] = ["phrase", "transpose"];
const MARKER_KEYS: [&str; 3] = ["loop_start", "loop_back", "stop"];
const MAX_NAME_LEN: usize = 8;
const MAX_TRACKS: usize = 8;
const MAX_CHAIN_ENTRIES: usize = 16;
const INSTRUMENT_MODULE: &str = "instruments.";
pub const REST: &str = "-";
pub const TIE: &str = "&";
const HOP: &str = "HOP";
const HOP_STOP: usize = 0xFF;

#[derive(Clone, Debug, PartialEq)]
pub struct NekomataSong {
    pub bpm: f64,
    pub instruments: BTreeMap<String, String>,
    pub phrases: BTreeMap<String, NekomataPhrase>,
    pub chains: BTreeMap<String, Vec<NekomataEntry>>,
    pub rows: Vec<NekomataRow>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NekomataPhrase {
    pub steps_per_beat: f64,
    pub instrument: Option<String>,
    pub steps: Vec<NekomataStep>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NekomataStep {
    pub note: String,
    pub volume: Option<f64>,
    pub instrument: Option<String>,
    pub commands: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NekomataEntry {
    pub phrase: String,
    pub transpose: i32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NekomataRow {
    pub cells: Vec<Option<String>>,
    pub loop_start: bool,
    pub loop_back: bool,
    pub stop: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlayedStep {
    pub note: String,
    pub volume: f64,
    pub instrument: String,
}

impl NekomataSong {
    pub fn cell(&self, row: usize, track: usize) -> Option<&str> {
        self.rows[row].cells.get(track)?.as_deref()
    }

    pub fn entries(&self, row: usize, track: usize) -> Option<&[NekomataEntry]> {
        self.chains.get(self.cell(row, track)?).map(Vec::as_slice)
    }

    pub fn phrase_at(&self, row: usize, track: usize) -> Option<&NekomataPhrase> {
        let [entry] = self.entries(row, track)? else {
            panic!("row {row} track {track} holds more than one entry");
        };
        self.phrases.get(&entry.phrase)
    }

    pub fn played_steps(&self, row: usize, track: usize) -> Vec<PlayedStep> {
        let phrase = self
            .phrase_at(row, track)
            .unwrap_or_else(|| panic!("no phrase on row {row} track {track}"));
        let mut instrument = phrase.instrument.clone().unwrap_or_default();
        let mut held_volume = 1.0;
        phrase
            .steps
            .iter()
            .map(|step| {
                if let Some(named) = &step.instrument {
                    instrument.clone_from(named);
                }
                let volume = match (step.note.as_str(), step.volume) {
                    (TIE, None) => held_volume,
                    (_, volume) => volume.unwrap_or(1.0),
                };
                if step.note != REST {
                    held_volume = volume;
                }
                PlayedStep {
                    note: step.note.clone(),
                    volume,
                    instrument: instrument.clone(),
                }
            })
            .collect()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TimedStep {
    pub tick: f64,
    pub ticks: f64,
    pub note: String,
    pub volume: f64,
    pub commands: Vec<String>,
}

impl NekomataPhrase {
    fn hop_from(&self, first: usize) -> Option<(usize, usize)> {
        self.steps[first..]
            .iter()
            .enumerate()
            .find_map(|(offset, step)| {
                let to = step
                    .commands
                    .iter()
                    .find_map(|command| command.strip_prefix(HOP))?;
                Some((first + offset, usize::from_str_radix(to, 16).unwrap()))
            })
    }

    fn first_pass_beats(&self) -> f64 {
        let last = self
            .hop_from(0)
            .map_or(self.steps.len() - 1, |(index, _)| index);
        (last + 1) as f64 / self.steps_per_beat
    }
}

impl NekomataSong {
    pub fn row_beats(&self, row: usize) -> f64 {
        (0..self.rows[row].cells.len())
            .filter_map(|track| self.phrase_at(row, track))
            .map(|phrase| phrase.first_pass_beats())
            .fold(0.0, f64::max)
    }

    pub fn row_ticks(&self, row: usize) -> f64 {
        self.ticks(self.row_beats(row))
    }

    fn ticks(&self, beats: f64) -> f64 {
        beats * 60.0 / self.bpm * PICO8_TICKS_PER_SECOND
    }

    pub fn timed_steps(&self, row: usize, track: usize) -> Vec<TimedStep> {
        let phrase = self.phrase_at(row, track).unwrap();
        let step_ticks = self.ticks(1.0 / phrase.steps_per_beat);
        let row_ticks = self.row_ticks(row);
        let mut held_volume = 1.0;
        let mut timed = Vec::new();
        let mut index = 0;
        loop {
            let tick = timed.len() as f64 * step_ticks;
            if tick > row_ticks - 1e-6 {
                break;
            }
            let step = &phrase.steps[index];
            held_volume = match step.note.as_str() {
                REST => 0.0,
                TIE => step.volume.unwrap_or(held_volume),
                _ => step.volume.unwrap_or(1.0),
            };
            timed.push(TimedStep {
                tick,
                ticks: step_ticks.min(row_ticks - tick),
                note: step.note.clone(),
                volume: held_volume,
                commands: step.commands.clone(),
            });
            index = match phrase.hop_from(index).filter(|&(at, _)| at == index) {
                Some((_, HOP_STOP)) => break,
                Some((_, to)) => to,
                None => (index + 1) % phrase.steps.len(),
            };
        }
        timed
    }

    pub fn notes_played_in_row(&self, row: usize, track: usize) -> Vec<String> {
        let Some(phrase) = self.phrase_at(row, track) else {
            return Vec::new();
        };
        let steps_in_row = (self.row_beats(row) * phrase.steps_per_beat - 1e-9).ceil() as usize;
        let mut notes = Vec::new();
        let mut index = 0;
        while notes.len() < steps_in_row {
            notes.push(phrase.steps[index].note.clone());
            index = match phrase.hop_from(index).filter(|&(at, _)| at == index) {
                Some((_, HOP_STOP)) => break,
                Some((_, to)) => to,
                None if index + 1 == phrase.steps.len() => 0,
                None => index + 1,
            };
        }
        notes
    }
}

pub fn read_song(text: &str) -> Result<NekomataSong, String> {
    let table = plain_data::read(text)?;
    only_keys(&table, &SONG_KEYS, "a song file")?;
    no_positional(&table, "a song file")?;
    let bpm = match table.get("bpm") {
        None => 120.0,
        Some(value) => positive(value, "bpm")?,
    };
    let song = NekomataSong {
        bpm,
        instruments: instruments(table.get("instruments"))?,
        phrases: named_tables(table.get("phrases"), "phrases")?
            .into_iter()
            .map(|(name, value)| Ok((name.clone(), phrase(&name, value)?)))
            .collect::<Result<_, String>>()?,
        chains: named_tables(table.get("chains"), "chains")?
            .into_iter()
            .map(|(name, value)| Ok((name.clone(), chain(&name, value)?)))
            .collect::<Result<_, String>>()?,
        rows: list(table.get("rows"), "rows")?
            .iter()
            .enumerate()
            .map(|(index, value)| row(index, value))
            .collect::<Result<_, String>>()?,
    };
    compile_problem(&song).map_or(Ok(song), Err)
}

pub fn read_tune_list(text: &str) -> Result<BTreeMap<String, usize>, String> {
    let table = plain_data::read(text)?;
    no_positional(&table, "a Tune list")?;
    table
        .named
        .iter()
        .map(|(name, value)| match value {
            Value::Number(row) if row.fract() == 0.0 && *row >= 0.0 => {
                Ok((name.clone(), *row as usize))
            }
            _ => Err(format!("Tune `{name}` has no row")),
        })
        .collect()
}

fn only_keys(table: &Table, keys: &[&str], what: &str) -> Result<(), String> {
    match table
        .named
        .iter()
        .find(|(key, _)| !keys.contains(&key.as_str()))
    {
        Some((key, _)) => Err(format!("`{key}` isn't part of {what}")),
        None => Ok(()),
    }
}

fn no_positional(table: &Table, what: &str) -> Result<(), String> {
    if table.positional.is_empty() {
        Ok(())
    } else {
        Err(format!("{what} holds a value with no key"))
    }
}

fn positive(value: &Value, what: &str) -> Result<f64, String> {
    match value {
        Value::Number(number) if *number > 0.0 && number.is_finite() => Ok(*number),
        _ => Err(format!("{what} must be a positive number")),
    }
}

fn table<'a>(value: Option<&'a Value>, what: &str) -> Result<Option<&'a Table>, String> {
    match value {
        None => Ok(None),
        Some(Value::Table(table)) => Ok(Some(table)),
        Some(_) => Err(format!("{what} must be a table")),
    }
}

fn named_tables(value: Option<&Value>, what: &str) -> Result<Vec<(String, Value)>, String> {
    let Some(table) = table(value, what)? else {
        return Ok(Vec::new());
    };
    no_positional(table, what)?;
    Ok(table.named.clone())
}

fn list<'a>(value: Option<&'a Value>, what: &str) -> Result<&'a [Value], String> {
    let Some(table) = table(value, what)? else {
        return Ok(&[]);
    };
    if !table.named.is_empty() {
        return Err(format!("{what} must be a list"));
    }
    Ok(&table.positional)
}

fn text<'a>(value: &'a Value, what: &str) -> Result<&'a str, String> {
    match value {
        Value::Text(text) => Ok(text),
        _ => Err(format!("{what} must be a string")),
    }
}

fn is_valid_name(name: &str) -> bool {
    (1..=MAX_NAME_LEN).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

fn is_file_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-'))
}

fn instruments(value: Option<&Value>) -> Result<BTreeMap<String, String>, String> {
    named_tables(value, "instruments")?
        .into_iter()
        .map(|(name, value)| {
            let file = match &value {
                Value::Require(module) => module.strip_prefix(INSTRUMENT_MODULE),
                _ => None,
            }
            .filter(|file| is_file_name(file))
            .ok_or_else(|| format!("instruments.{name} isn't require(\"instruments.<name>\")"))?;
            Ok((name, file.to_owned()))
        })
        .collect()
}

fn phrase(name: &str, value: Value) -> Result<NekomataPhrase, String> {
    if !is_valid_name(name) {
        return Err(format!(
            "phrase '{name}': a name is 1 to 8 of a-z, 0-9 and _"
        ));
    }
    let Value::Table(table) = value else {
        return Err(format!("phrase '{name}' must be a table"));
    };
    only_keys(&table, &PHRASE_KEYS, "a phrase")?;
    no_positional(&table, "a phrase")?;
    let steps_per_beat = match table.get("steps_per_beat") {
        None => 4.0,
        Some(value) => positive(value, "steps_per_beat")?,
    };
    let instrument = table
        .get("instrument")
        .map(|value| text(value, "instrument").map(str::to_owned))
        .transpose()?;
    let steps = list(table.get("steps"), "steps")?
        .iter()
        .map(step)
        .collect::<Result<Vec<_>, String>>()?;
    if steps.is_empty() {
        return Err(format!("phrase '{name}' has no steps"));
    }
    Ok(NekomataPhrase {
        steps_per_beat,
        instrument,
        steps,
    })
}

fn is_note(note: &str) -> bool {
    let mut chars = note.chars();
    let letter = chars.next().is_some_and(|ch| ('A'..='G').contains(&ch));
    let rest: String = chars.collect();
    let octave = rest
        .strip_prefix('#')
        .or_else(|| rest.strip_prefix('b'))
        .unwrap_or(&rest);
    letter && !octave.is_empty() && octave.parse::<i32>().is_ok()
}

fn note_token(note: &str) -> Result<String, String> {
    if note == REST || note == TIE || is_note(note) {
        Ok(note.to_owned())
    } else {
        Err(format!("`{note}` is not a note, a rest or a tie"))
    }
}

fn step(value: &Value) -> Result<NekomataStep, String> {
    let table = match value {
        Value::Text(note) => {
            return Ok(NekomataStep {
                note: note_token(note)?,
                volume: None,
                instrument: None,
                commands: Vec::new(),
            });
        }
        Value::Table(table) => table,
        _ => return Err("a step is a note string or a step table".to_owned()),
    };
    only_keys(table, &STEP_KEYS, "a step")?;
    let note = match (table.positional.as_slice(), table.get("note")) {
        ([], Some(note)) | ([note], None) => note_token(text(note, "note")?)?,
        _ => return Err("a step table needs one note".to_owned()),
    };
    let volume = match table.get("volume") {
        None => None,
        Some(Value::Number(volume)) if (0.0..=1.0).contains(volume) => Some(*volume),
        Some(_) => return Err("volume must be a number from 0 to 1".to_owned()),
    };
    let instrument = table
        .get("instrument")
        .map(|value| text(value, "instrument").map(str::to_owned))
        .transpose()?;
    let commands = COMMAND_KEYS
        .iter()
        .filter_map(|key| table.get(key))
        .map(|value| command(text(value, "a command")?))
        .collect::<Result<Vec<String>, String>>()?;
    if let Some(refused) = commands.iter().find(|command| !carries(&note, command)) {
        return Err(format!("a `{note}` step cannot carry `{refused}`"));
    }
    Ok(NekomataStep {
        note,
        volume,
        instrument,
        commands,
    })
}

fn carries(note: &str, command: &str) -> bool {
    let kind = &command[..3];
    match note {
        REST => !NOTE_ONLY_COMMANDS.contains(&kind) && !NOTE_OR_TIE_COMMANDS.contains(&kind),
        TIE => !NOTE_ONLY_COMMANDS.contains(&kind),
        _ => true,
    }
}

fn command(command: &str) -> Result<String, String> {
    let bytes = command.as_bytes();
    let well_formed = bytes.len() == 5
        && bytes[..3].iter().all(u8::is_ascii_uppercase)
        && bytes[3..]
            .iter()
            .all(|b| b.is_ascii_digit() || (b'A'..=b'F').contains(b));
    if well_formed {
        Ok(command.to_owned())
    } else {
        Err(format!("`{command}` is not a step command"))
    }
}

fn chain(name: &str, value: Value) -> Result<Vec<NekomataEntry>, String> {
    if !is_valid_name(name) {
        return Err(format!(
            "chain '{name}': a name is 1 to 8 of a-z, 0-9 and _"
        ));
    }
    let entries = list(Some(&value), "a chain")?
        .iter()
        .map(entry)
        .collect::<Result<Vec<_>, String>>()?;
    if !(1..=MAX_CHAIN_ENTRIES).contains(&entries.len()) {
        return Err(format!("chain '{name}' holds 1 to 16 entries"));
    }
    Ok(entries)
}

fn entry(value: &Value) -> Result<NekomataEntry, String> {
    match value {
        Value::Text(phrase) => Ok(NekomataEntry {
            phrase: phrase.clone(),
            transpose: 0,
        }),
        Value::Table(table) => {
            only_keys(table, &ENTRY_KEYS, "a chain entry")?;
            no_positional(table, "a chain entry")?;
            let phrase = text(
                table.get("phrase").ok_or("a chain entry needs a phrase")?,
                "phrase",
            )?;
            let transpose = match table.get("transpose") {
                None => 0,
                Some(Value::Number(semitones)) if semitones.fract() == 0.0 => *semitones as i32,
                Some(_) => return Err("transpose must be whole semitones".to_owned()),
            };
            Ok(NekomataEntry {
                phrase: phrase.to_owned(),
                transpose,
            })
        }
        _ => Err("a chain entry is a phrase name or an entry table".to_owned()),
    }
}

fn row(index: usize, value: &Value) -> Result<NekomataRow, String> {
    let Value::Table(table) = value else {
        return Err(format!("row {index} must be a table"));
    };
    if let Some((key, _)) = table
        .named
        .iter()
        .find(|(key, _)| !MARKER_KEYS.contains(&key.as_str()))
    {
        return Err(format!(
            "row {index}: unknown key `{key}`; a row holds chain names and `loop_start`, `loop_back`, `stop`"
        ));
    }
    if table.positional.len() > MAX_TRACKS {
        return Err(format!("row {index} holds more than 8 cells"));
    }
    let cells = table
        .positional
        .iter()
        .map(|cell| match cell {
            Value::Bool(false) => Ok(None),
            Value::Text(name) if name.is_empty() => Ok(None),
            Value::Text(name) => Ok(Some(name.clone())),
            _ => Err(format!("row {index}: a cell is a chain name or false")),
        })
        .collect::<Result<_, String>>()?;
    let marker = |key: &str| match table.get(key) {
        None => Ok(false),
        Some(Value::Bool(on)) => Ok(*on),
        Some(_) => Err(format!("row {index}: `{key}` must be a boolean")),
    };
    Ok(NekomataRow {
        cells,
        loop_start: marker("loop_start")?,
        loop_back: marker("loop_back")?,
        stop: marker("stop")?,
    })
}

fn compile_problem(song: &NekomataSong) -> Option<String> {
    if song.rows.is_empty() {
        return Some("a song needs at least one row".to_owned());
    }
    for (name, phrase) in &song.phrases {
        let first_named = phrase.steps[0].instrument.as_ref();
        if phrase.instrument.is_none() && first_named.is_none() {
            return Some(format!("phrase '{name}' names no instrument"));
        }
        let named = phrase.instrument.iter().chain(
            phrase
                .steps
                .iter()
                .filter_map(|step| step.instrument.as_ref()),
        );
        for instrument in named {
            if !song.instruments.contains_key(instrument) {
                return Some(format!(
                    "phrase '{name}' uses instrument '{instrument}', which the song lacks"
                ));
            }
        }
    }
    for (name, entries) in &song.chains {
        if let Some(entry) = entries
            .iter()
            .find(|entry| !song.phrases.contains_key(&entry.phrase))
        {
            return Some(format!("chain '{name}' uses phrase '{}'", entry.phrase));
        }
    }
    for (index, row) in song.rows.iter().enumerate() {
        if let Some(cell) = row
            .cells
            .iter()
            .flatten()
            .find(|cell| !song.chains.contains_key(*cell))
        {
            return Some(format!("row {index} uses chain '{cell}'"));
        }
    }
    None
}
