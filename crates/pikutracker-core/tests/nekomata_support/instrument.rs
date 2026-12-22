use super::plain_data::{self, Table, Value};

const TOP_KEYS: [&str; 5] = ["freq", "volume", "reverb", "delay_send", "pan"];
const PART_KEYS: [&str; 27] = [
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
];
const FLAT_ENVELOPE_KEYS: [&str; 5] = ["attack", "hold", "decay", "sustain", "release"];
const MAX_PARTS: usize = 2;

#[derive(Clone, Debug, PartialEq)]
pub struct NekomataInstrument {
    pub models: Vec<String>,
}

pub fn read_instrument(text: &str) -> Result<NekomataInstrument, String> {
    let table = plain_data::read(text)?;
    if !table.positional.is_empty() {
        return Err("an instrument holds a value with no key".to_owned());
    }
    let models = match table.get("parts") {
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
    Ok(NekomataInstrument { models })
}

fn part(table: &Table, also_allowed: &[&str]) -> Result<String, String> {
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
    match table.get("model") {
        Some(Value::Synth(model)) => Ok(model.clone()),
        None => Ok("VA".to_owned()),
        Some(_) => Err("`model` must be a synth model".to_owned()),
    }
}
