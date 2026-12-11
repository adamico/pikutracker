pub(super) const VOICES: usize = 3;
pub(super) const SONG_HEADER: &[u8; 4] = b"GTS5";

const NAME_BYTES: usize = 32;
const INSTRUMENT_NAME_BYTES: usize = 16;
const ORDERLIST_END: u8 = 0xFF;
const PATTERN_END: PatternRow = PatternRow {
    note: 0xFF,
    instrument: 0,
    command: 0,
    data: 0,
};
const UNUSED_FILTER_TABLE: &[(u8, u8)] = &[];
const EDITOR_INFO: u8 = 0x1F;
const REST_IS_KEYOFF: u8 = 0x9B;
const UNWRITABLE_CHARACTER: char = '?';

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct PatternRow {
    pub(super) note: u8,
    pub(super) instrument: u8,
    pub(super) command: u8,
    pub(super) data: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct GoatInstrument {
    pub(super) attack_decay: u8,
    pub(super) sustain_release: u8,
    pub(super) wave_pointer: u8,
    pub(super) pulse_pointer: u8,
    pub(super) gate_timer: u8,
    pub(super) first_wave: u8,
    pub(super) name: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct EditorInfo {
    pub(super) optimize_pulse: bool,
    pub(super) optimize_realtime: bool,
    pub(super) ntsc: bool,
    pub(super) sid_model: u8,
    pub(super) hard_restart_adsr: u32,
    pub(super) multiplier: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Orderlist {
    pub(super) entries: Vec<u8>,
    pub(super) restart: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct GoatSong {
    pub(super) name: String,
    pub(super) subtunes: Vec<[Orderlist; VOICES]>,
    pub(super) instruments: Vec<GoatInstrument>,
    pub(super) wave_table: Vec<(u8, u8)>,
    pub(super) pulse_table: Vec<(u8, u8)>,
    pub(super) speed_table: Vec<(u8, u8)>,
    pub(super) patterns: Vec<Vec<PatternRow>>,
    pub(super) editor_info: EditorInfo,
}

impl GoatSong {
    pub(super) fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = SONG_HEADER.to_vec();
        push_text(&mut bytes, &self.name, NAME_BYTES);
        push_text(&mut bytes, "", NAME_BYTES);
        push_text(&mut bytes, "", NAME_BYTES);
        bytes.push(count_byte(self.subtunes.len()));
        for orderlist in self.subtunes.iter().flatten() {
            bytes.push(count_byte(orderlist.entries.len() + 1));
            bytes.extend(&orderlist.entries);
            bytes.push(ORDERLIST_END);
            bytes.push(orderlist.restart);
        }
        bytes.push(count_byte(self.instruments.len()));
        for instrument in &self.instruments {
            bytes.extend([
                instrument.attack_decay,
                instrument.sustain_release,
                instrument.wave_pointer,
                instrument.pulse_pointer,
                0,
                0,
                0,
                instrument.gate_timer,
                instrument.first_wave,
            ]);
            push_text(&mut bytes, &instrument.name, INSTRUMENT_NAME_BYTES);
        }
        push_table(&mut bytes, &self.wave_table);
        push_table(&mut bytes, &self.pulse_table);
        push_table(&mut bytes, UNUSED_FILTER_TABLE);
        push_table(&mut bytes, &self.speed_table);
        bytes.push(count_byte(self.patterns.len()));
        for pattern in &self.patterns {
            bytes.push(count_byte(pattern.len() + 1));
            for row in pattern.iter().chain([&PATTERN_END]) {
                bytes.extend([row.note, row.instrument, row.command, row.data]);
            }
        }
        self.editor_info.push_to(&mut bytes);
        bytes.extend([REST_IS_KEYOFF, 0]);
        bytes
    }
}

impl EditorInfo {
    fn push_to(self, bytes: &mut Vec<u8>) {
        bytes.extend([
            EDITOR_INFO,
            0,
            u8::from(self.optimize_pulse),
            u8::from(self.optimize_realtime),
            u8::from(self.ntsc),
            self.sid_model,
        ]);
        bytes.extend(self.hard_restart_adsr.to_le_bytes());
        bytes.extend(self.multiplier.to_le_bytes());
        bytes.extend((VOICES as u32).to_le_bytes());
        bytes.push(0);
    }
}

pub(super) fn written_song_name(name: &str) -> String {
    written_text(name, NAME_BYTES)
}

pub(super) fn written_instrument_name(name: &str) -> String {
    written_text(name, INSTRUMENT_NAME_BYTES)
}

fn written_text(text: &str, field: usize) -> String {
    text.chars()
        .map(|ch| {
            if ch.is_ascii_graphic() || ch == ' ' {
                ch
            } else {
                UNWRITABLE_CHARACTER
            }
        })
        .take(field - 1)
        .collect()
}

fn count_byte(count: usize) -> u8 {
    u8::try_from(count).expect("GoatTracker counts fit a byte")
}

fn push_text(bytes: &mut Vec<u8>, text: &str, field: usize) {
    let mut padded = text.as_bytes().to_vec();
    padded.resize(field, 0);
    bytes.extend(padded);
}

fn push_table(bytes: &mut Vec<u8>, rows: &[(u8, u8)]) {
    bytes.push(count_byte(rows.len()));
    bytes.extend(rows.iter().map(|(left, _)| *left));
    bytes.extend(rows.iter().map(|(_, right)| *right));
}
