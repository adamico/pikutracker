const INDENT: &str = "  ";
const MAX_INLINE: usize = 72;
const KEYWORDS: [&str; 22] = [
    "and", "break", "do", "else", "elseif", "end", "false", "for", "function", "goto", "if", "in",
    "local", "nil", "not", "or", "repeat", "return", "then", "true", "until", "while",
];

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Lua {
    Number(f64),
    Text(String),
    Bool(bool),
    Synth(&'static str),
    Require(String),
    Table {
        items: Vec<Lua>,
        fields: Vec<(String, Lua)>,
    },
}

impl Lua {
    pub(super) fn text(text: impl Into<String>) -> Self {
        Self::Text(text.into())
    }

    pub(super) const fn list(items: Vec<Self>) -> Self {
        Self::Table {
            items,
            fields: Vec::new(),
        }
    }

    pub(super) fn fields<K: Into<String>>(fields: impl IntoIterator<Item = (K, Self)>) -> Self {
        Self::Table {
            items: Vec::new(),
            fields: fields
                .into_iter()
                .map(|(key, value)| (key.into(), value))
                .collect(),
        }
    }

    pub(super) fn with_fields<K: Into<String>>(
        self,
        more: impl IntoIterator<Item = (K, Self)>,
    ) -> Self {
        let Self::Table { items, mut fields } = self else {
            return self;
        };
        fields.extend(more.into_iter().map(|(key, value)| (key.into(), value)));
        Self::Table { items, fields }
    }

    const fn is_table(&self) -> bool {
        matches!(self, Self::Table { .. })
    }
}

pub(super) fn plain_data_file(header: &str, value: &Lua) -> String {
    let mut text = format!("-- {header}\nreturn ");
    write_value(&mut text, value, 0);
    text.push('\n');
    text
}

fn write_value(out: &mut String, value: &Lua, depth: usize) {
    match value {
        Lua::Number(number) => out.push_str(&number.to_string()),
        Lua::Text(text) => out.push_str(&quoted(text)),
        Lua::Bool(on) => out.push_str(if *on { "true" } else { "false" }),
        Lua::Synth(name) => {
            out.push_str("synth.");
            out.push_str(name);
        }
        Lua::Require(module) => {
            out.push_str("require(");
            out.push_str(&quoted(module));
            out.push(')');
        }
        Lua::Table { items, fields } => write_table(out, items, fields, depth),
    }
}

fn write_table(out: &mut String, items: &[Lua], fields: &[(String, Lua)], depth: usize) {
    let parts: Vec<String> = items
        .iter()
        .map(|item| inline(item, depth + 1))
        .chain(
            fields
                .iter()
                .map(|(key, value)| format!("{} = {}", key_text(key), inline(value, depth + 1))),
        )
        .collect();
    if parts.is_empty() {
        out.push_str("{}");
        return;
    }
    let nested = items
        .iter()
        .chain(fields.iter().map(|(_, value)| value))
        .any(Lua::is_table);
    let one_line = format!("{{ {} }}", parts.join(", "));
    let fits = !one_line.contains('\n') && one_line.len() <= MAX_INLINE;
    if fits && !nested {
        out.push_str(&one_line);
        return;
    }
    let inner = INDENT.repeat(depth + 1);
    let lines = if fields.is_empty() {
        packed_lines(parts, MAX_INLINE.saturating_sub(inner.len()))
    } else {
        parts.into_iter().map(|part| format!("{part},")).collect()
    };
    out.push_str("{\n");
    for line in lines {
        out.push_str(&inner);
        out.push_str(&line);
        out.push('\n');
    }
    out.push_str(&INDENT.repeat(depth));
    out.push('}');
}

fn packed_lines(parts: Vec<String>, width: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for part in parts {
        let item = format!("{part},");
        match lines.last_mut() {
            Some(line) if !part.contains('\n') && line.len() + 1 + item.len() <= width => {
                line.push(' ');
                line.push_str(&item);
            }
            _ => lines.push(item),
        }
    }
    lines
}

fn inline(value: &Lua, depth: usize) -> String {
    let mut text = String::new();
    write_value(&mut text, value, depth);
    text
}

fn key_text(key: &str) -> String {
    let is_name = key
        .chars()
        .next()
        .is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '_')
        && key
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        && !KEYWORDS.contains(&key);
    if is_name {
        key.to_owned()
    } else {
        format!("[{}]", quoted(key))
    }
}

fn quoted(text: &str) -> String {
    let mut quoted = String::from("\"");
    for ch in text.chars() {
        match ch {
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),
            '\n' => quoted.push_str("\\n"),
            _ => quoted.push(ch),
        }
    }
    quoted.push('"');
    quoted
}
