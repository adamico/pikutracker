use super::plain_data::{self, Table, Value};

const TOP_KEYS: [&str; 5] = ["freq", "volume", "reverb", "delay_send", "pan"];
const PART_KEYS: [&str; 35] = [
    "model",
    "filter",
    "shape",
    "low_pass_gate",
    "dx7",
    "mods",
    "words",
    "harmonics",
    "timbre",
    "morph",
    "transpose",
    "detune",
    "pin",
    "delay",
    "cutoff",
    "resonance",
    "amp",
    "aux",
    "gate_decay",
    "gate_color",
    "attack",
    "hold",
    "decay",
    "sustain",
    "release",
    "slide",
    "slide_ms",
    "pan",
    "sample",
    "play_mode",
    "start",
    "loop_start",
    "length",
    "slices",
    "degrade",
];
const PLAY_MODES: [&str; 6] = [
    "FORWARD",
    "REVERSE",
    "FORWARD_LOOP",
    "REVERSE_LOOP",
    "PING_PONG",
    "REVERSE_PING_PONG",
];
const FILTERS: [&str; 4] = ["LOWPASS", "HIGHPASS", "BANDPASS", "NOTCH"];
const SAMPLE_FRACTIONS: [&str; 3] = ["start", "loop_start", "length"];
const MAX_SLICES: f64 = 128.0;
const FLAT_ENVELOPE_KEYS: [&str; 5] = ["attack", "hold", "decay", "sustain", "release"];
const MAX_PARTS: usize = 2;

#[derive(Clone, Debug, PartialEq)]
pub struct NekomataInstrument {
    pub volume: f64,
    pub parts: Vec<NekomataPart>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NekomataPart {
    pub plays: Plays,
    pub amp: f64,
    pub filter: Option<PartFilter>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PartFilter {
    pub kind: String,
    pub cutoff: f64,
    pub resonance: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Plays {
    Model(String),
    Sample(SamplePlay),
}

#[derive(Clone, Debug, PartialEq)]
pub struct SamplePlay {
    pub name: String,
    pub play_mode: String,
    pub start: f64,
    pub loop_start: f64,
    pub length: f64,
    pub slices: Option<u8>,
}

impl NekomataInstrument {
    pub fn only_part(&self) -> &NekomataPart {
        let [part] = &self.parts[..] else {
            panic!("expected one part, got {:?}", self.parts);
        };
        part
    }

    pub fn only_sample(&self) -> &SamplePlay {
        match &self.only_part().plays {
            Plays::Sample(sample) => sample,
            Plays::Model(model) => panic!("expected a sample, got the model {model}"),
        }
    }

    pub fn level(&self) -> f64 {
        self.volume * self.only_part().amp
    }
}

pub fn read_instrument(text: &str) -> Result<NekomataInstrument, String> {
    let table = plain_data::read(text)?;
    if !table.positional.is_empty() {
        return Err("an instrument holds a value with no key".to_owned());
    }
    let parts = match table.get("parts") {
        None => vec![part(&table, &TOP_KEYS)?],
        Some(Value::Table(parts)) => {
            if let Some((key, _)) = table
                .named
                .iter()
                .find(|(key, _)| key != "parts" && !TOP_KEYS.contains(&key.as_str()))
            {
                return Err(format!("`{key}` isn't allowed beside `parts`"));
            }
            if !parts.named.is_empty() || !(1..=MAX_PARTS).contains(&parts.positional.len()) {
                return Err("`parts` is a list of 1 or 2 parts".to_owned());
            }
            parts
                .positional
                .iter()
                .map(|part_value| match part_value {
                    Value::Table(part_table) => part(part_table, &[]),
                    _ => Err("a part must be a table".to_owned()),
                })
                .collect::<Result<_, String>>()?
        }
        Some(_) => return Err("`parts` must be a table".to_owned()),
    };
    Ok(NekomataInstrument {
        volume: number(&table, "volume")?.unwrap_or(1.0),
        parts,
    })
}

fn part(table: &Table, also_allowed: &[&str]) -> Result<NekomataPart, String> {
    if let Some((key, _)) = table.named.iter().find(|(key, _)| {
        !PART_KEYS.contains(&key.as_str()) && !also_allowed.contains(&key.as_str())
    }) {
        return Err(format!("`{key}` isn't an instrument key"));
    }
    let has_mods = table.get("mods").is_some();
    if has_mods
        && FLAT_ENVELOPE_KEYS
            .iter()
            .any(|key| table.get(key).is_some())
    {
        return Err("it mixes `mods` with flat envelope fields".to_owned());
    }
    Ok(NekomataPart {
        plays: plays(table)?,
        amp: number(table, "amp")?.unwrap_or(1.0),
        filter: part_filter(table)?,
    })
}

fn part_filter(table: &Table) -> Result<Option<PartFilter>, String> {
    let kind = match table.get("filter") {
        None => return Ok(None),
        Some(Value::Synth(kind)) if FILTERS.contains(&kind.as_str()) => kind.clone(),
        Some(_) => return Err("`filter` must be a filter".to_owned()),
    };
    Ok(Some(PartFilter {
        kind,
        cutoff: number(table, "cutoff")?.unwrap_or(1.0),
        resonance: number(table, "resonance")?.unwrap_or(0.0),
    }))
}

fn number(table: &Table, key: &str) -> Result<Option<f64>, String> {
    match table.get(key) {
        None => Ok(None),
        Some(&Value::Number(number)) => Ok(Some(number)),
        Some(_) => Err(format!("`{key}` must be a number")),
    }
}

fn plays(table: &Table) -> Result<Plays, String> {
    match (table.get("model"), table.get("sample")) {
        (Some(_), Some(_)) => Err("a part plays a `model` or a `sample`, not both".to_owned()),
        (None, Some(Value::Text(name))) => Ok(Plays::Sample(sample_play(table, name)?)),
        (None, Some(_)) => Err("`sample` must be a name".to_owned()),
        (Some(Value::Synth(model)), None) => Ok(Plays::Model(model.clone())),
        (None, None) => Ok(Plays::Model("VA".to_owned())),
        (Some(_), None) => Err("`model` must be a synth model".to_owned()),
    }
}

fn sample_play(table: &Table, name: &str) -> Result<SamplePlay, String> {
    let play_mode = match table.get("play_mode") {
        None => "FORWARD".to_owned(),
        Some(Value::Synth(mode)) if PLAY_MODES.contains(&mode.as_str()) => mode.clone(),
        Some(_) => return Err("`play_mode` must be a play mode".to_owned()),
    };
    for key in SAMPLE_FRACTIONS {
        if number(table, key)?.is_some_and(|fraction| !(0.0..=1.0).contains(&fraction)) {
            return Err(format!("`{key}` must be from 0 to 1"));
        }
    }
    let slices = match number(table, "slices")? {
        None => None,
        Some(slices) if slices.fract() == 0.0 && (1.0..=MAX_SLICES).contains(&slices) => {
            Some(slices as u8)
        }
        Some(_) => return Err("`slices` must be a whole number from 1 to 128".to_owned()),
    };
    Ok(SamplePlay {
        name: name.to_owned(),
        play_mode,
        start: number(table, "start")?.unwrap_or(0.0),
        loop_start: number(table, "loop_start")?.unwrap_or(0.0),
        length: number(table, "length")?.unwrap_or(1.0),
        slices,
    })
}
