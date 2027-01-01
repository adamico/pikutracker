const SYNTH_CONSTANTS: [&str; 60] = [
    "AHD",
    "ADSR",
    "DRUM",
    "FOREVER",
    "LEVEL",
    "PITCH",
    "HARMONICS",
    "TIMBRE",
    "MORPH",
    "CUTOFF",
    "RESONANCE",
    "AUX",
    "LFO_TRIANGLE",
    "LFO_SINE",
    "LFO_RAMP_UP",
    "LFO_RAMP_DOWN",
    "LFO_SQUARE",
    "SYNC_4_1",
    "SYNC_2_1",
    "SYNC_1_1",
    "SYNC_1_2",
    "SYNC_1_4",
    "SYNC_1_8",
    "SYNC_1_16",
    "SYNC_1_32",
    "SYNC_1_4T",
    "SYNC_1_8T",
    "SYNC_1_16T",
    "VA",
    "WAVESHAPING",
    "FM2",
    "FORMANT",
    "ADDITIVE",
    "WAVETABLE",
    "CHORDS",
    "SPEECH",
    "SWARM",
    "FILTERED_NOISE",
    "PARTICLE",
    "STRING",
    "MODAL",
    "BASS_DRUM",
    "SNARE",
    "HI_HAT",
    "VA_VCF",
    "PHASE_DISTORTION",
    "SIX_OP",
    "WAVE_TERRAIN",
    "STRING_MACHINE",
    "CHIPTUNE",
    "LOWPASS",
    "HIGHPASS",
    "BANDPASS",
    "NOTCH",
    "FORWARD",
    "REVERSE",
    "FORWARD_LOOP",
    "REVERSE_LOOP",
    "PING_PONG",
    "REVERSE_PING_PONG",
];

const LUA_KEYWORDS: [&str; 22] = [
    "and", "break", "do", "else", "elseif", "end", "false", "for", "function", "goto", "if", "in",
    "local", "nil", "not", "or", "repeat", "return", "then", "true", "until", "while",
];

const MAX_DEPTH: usize = 16;
const REQUIRABLE: [&str; 2] = ["instruments.", "words."];

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Number(f64),
    Text(String),
    Bool(bool),
    Table(Table),
    Synth(String),
    Require(String),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Table {
    pub positional: Vec<Value>,
    pub named: Vec<(String, Value)>,
}

impl Table {
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.named
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value)
    }
}

pub fn read(text: &str) -> Result<Table, String> {
    let mut reader = Reader {
        chars: text.chars().collect(),
        at: 0,
    };
    reader.skip_blank()?;
    if reader.word().as_deref() != Some("return") {
        return Err("a plain-data file is one `return { ... }`".to_owned());
    }
    reader.skip_blank()?;
    let Value::Table(table) = reader.value(0)? else {
        return Err("it returns something other than a table".to_owned());
    };
    reader.skip_blank()?;
    if reader.at < reader.chars.len() {
        return Err(format!("it has more after the table at {}", reader.at));
    }
    Ok(table)
}

struct Reader {
    chars: Vec<char>,
    at: usize,
}

impl Reader {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.at).copied()
    }

    fn peek_at(&self, ahead: usize) -> Option<char> {
        self.chars.get(self.at + ahead).copied()
    }

    fn starts_with(&self, text: &str) -> bool {
        text.chars()
            .enumerate()
            .all(|(index, ch)| self.peek_at(index) == Some(ch))
    }

    fn skip_blank(&mut self) -> Result<(), String> {
        loop {
            while self.peek().is_some_and(char::is_whitespace) {
                self.at += 1;
            }
            if !self.starts_with("--") {
                return Ok(());
            }
            self.at += 2;
            if let Some(level) = self.long_bracket_level() {
                self.skip_long_bracket(level)?;
            } else {
                while self.peek().is_some_and(|ch| ch != '\n') {
                    self.at += 1;
                }
            }
        }
    }

    fn long_bracket_level(&self) -> Option<usize> {
        if self.peek() != Some('[') {
            return None;
        }
        let mut level = 0;
        while self.peek_at(1 + level) == Some('=') {
            level += 1;
        }
        (self.peek_at(1 + level) == Some('[')).then_some(level)
    }

    fn skip_long_bracket(&mut self, level: usize) -> Result<(), String> {
        let close = format!("]{}]", "=".repeat(level));
        self.at += level + 2;
        while self.at < self.chars.len() {
            if self.starts_with(&close) {
                self.at += close.len();
                return Ok(());
            }
            self.at += 1;
        }
        Err("a long comment never ends".to_owned())
    }

    fn word(&mut self) -> Option<String> {
        let start = self.at;
        if !self
            .peek()
            .is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '_')
        {
            return None;
        }
        while self
            .peek()
            .is_some_and(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        {
            self.at += 1;
        }
        Some(self.chars[start..self.at].iter().collect())
    }

    fn expect(&mut self, ch: char) -> Result<(), String> {
        self.skip_blank()?;
        if self.peek() == Some(ch) {
            self.at += 1;
            Ok(())
        } else {
            Err(format!("expected `{ch}` at {}", self.at))
        }
    }

    fn value(&mut self, depth: usize) -> Result<Value, String> {
        self.skip_blank()?;
        match self.peek() {
            Some('{') => self.table(depth + 1).map(Value::Table),
            Some('"' | '\'') => self.text().map(Value::Text),
            Some('-') => {
                self.at += 1;
                self.skip_blank()?;
                match self.number()? {
                    Value::Number(number) => Ok(Value::Number(-number)),
                    _ => unreachable!(),
                }
            }
            Some(ch) if ch.is_ascii_digit() || ch == '.' => self.number(),
            Some(_) => self.named_value(),
            None => Err("the file ends inside a value".to_owned()),
        }
    }

    fn named_value(&mut self) -> Result<Value, String> {
        let at = self.at;
        let Some(word) = self.word() else {
            return Err(format!("not plain data at {at}"));
        };
        match word.as_str() {
            "true" => Ok(Value::Bool(true)),
            "false" => Ok(Value::Bool(false)),
            "synth" => {
                self.expect('.')?;
                let name = self.word().unwrap_or_default();
                if SYNTH_CONSTANTS.contains(&name.as_str()) {
                    Ok(Value::Synth(name))
                } else {
                    Err(format!(
                        "it uses `synth.{name}`; only synth constants are allowed"
                    ))
                }
            }
            "require" => self.require(),
            _ => Err(format!("`{word}` is not plain data")),
        }
    }

    fn require(&mut self) -> Result<Value, String> {
        self.skip_blank()?;
        let parenthesised = self.peek() == Some('(');
        if parenthesised {
            self.at += 1;
            self.skip_blank()?;
        }
        let module = self.text()?;
        if parenthesised {
            self.expect(')')?;
        }
        let allowed = REQUIRABLE.iter().any(|prefix| {
            module
                .strip_prefix(prefix)
                .is_some_and(|name| !name.is_empty())
        });
        if allowed {
            Ok(Value::Require(module))
        } else {
            Err(format!("it requires `{module}`"))
        }
    }

    fn text(&mut self) -> Result<String, String> {
        let Some(quote) = self.peek().filter(|ch| matches!(ch, '"' | '\'')) else {
            return Err(format!("expected a string at {}", self.at));
        };
        self.at += 1;
        let mut text = String::new();
        loop {
            let Some(ch) = self.peek() else {
                return Err("a string never ends".to_owned());
            };
            self.at += 1;
            match ch {
                '\n' => return Err("a string runs past its line".to_owned()),
                '\\' => text.push(self.escape()?),
                _ if ch == quote => return Ok(text),
                _ => text.push(ch),
            }
        }
    }

    fn escape(&mut self) -> Result<char, String> {
        let Some(ch) = self.peek() else {
            return Err("a string never ends".to_owned());
        };
        self.at += 1;
        Ok(match ch {
            'n' => '\n',
            't' => '\t',
            '\\' | '"' | '\'' => ch,
            _ => return Err(format!("unknown escape `\\{ch}`")),
        })
    }

    fn number(&mut self) -> Result<Value, String> {
        let start = self.at;
        if self.starts_with("0x") || self.starts_with("0X") {
            self.at += 2;
            while self.peek().is_some_and(|ch| ch.is_ascii_hexdigit()) {
                self.at += 1;
            }
            let digits: String = self.chars[start + 2..self.at].iter().collect();
            return i64::from_str_radix(&digits, 16)
                .map(|number| Value::Number(number as f64))
                .map_err(|_| format!("bad hex number at {start}"));
        }
        while self
            .peek()
            .is_some_and(|ch| ch.is_ascii_digit() || ch == '.')
        {
            self.at += 1;
        }
        if matches!(self.peek(), Some('e' | 'E')) {
            self.at += 1;
            if matches!(self.peek(), Some('-' | '+')) {
                self.at += 1;
            }
            while self.peek().is_some_and(|ch| ch.is_ascii_digit()) {
                self.at += 1;
            }
        }
        let text: String = self.chars[start..self.at].iter().collect();
        text.parse::<f64>()
            .map(Value::Number)
            .map_err(|_| format!("`{text}` is not a number"))
    }

    fn table(&mut self, depth: usize) -> Result<Table, String> {
        if depth >= MAX_DEPTH {
            return Err("tables nest too deep".to_owned());
        }
        self.expect('{')?;
        let mut table = Table::default();
        loop {
            self.skip_blank()?;
            if self.peek() == Some('}') {
                self.at += 1;
                return Ok(table);
            }
            self.field(&mut table, depth)?;
            self.skip_blank()?;
            match self.peek() {
                Some(',' | ';') => self.at += 1,
                Some('}') => {}
                _ => return Err(format!("expected `,` or `}}` at {}", self.at)),
            }
        }
    }

    fn field(&mut self, table: &mut Table, depth: usize) -> Result<(), String> {
        let Some(key) = self.key()? else {
            table.positional.push(self.value(depth)?);
            return Ok(());
        };
        if key == "loop" {
            return Err("`loop` is gone (ADR 0036)".to_owned());
        }
        if table.get(&key).is_some() {
            return Err(format!("it sets `{key}` twice"));
        }
        self.expect('=')?;
        let value = self.value(depth)?;
        table.named.push((key, value));
        Ok(())
    }

    fn key(&mut self) -> Result<Option<String>, String> {
        let start = self.at;
        if self.peek() == Some('[') {
            self.at += 1;
            self.skip_blank()?;
            let key = self.text()?;
            self.expect(']')?;
            return Ok(Some(key));
        }
        let Some(word) = self.word() else {
            return Ok(None);
        };
        self.skip_blank()?;
        if self.peek() == Some('=') && self.peek_at(1) != Some('=') {
            if LUA_KEYWORDS.contains(&word.as_str()) {
                return Err(format!("`{word}` is a Lua keyword, not a key"));
            }
            return Ok(Some(word));
        }
        self.at = start;
        Ok(None)
    }
}
