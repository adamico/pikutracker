#![allow(dead_code)]

use crate::picotron_support::in_folder;
use crate::support::pane_text;
use pikutracker_core::app::{Action, App, FileRequest, FileResponse, layout};
use pikutracker_core::c64_export::c64_target_hash;
use pikutracker_core::project::{C64Target, Project};

pub const SONG_NAME: &str = "music.sng";
pub const VOICES: usize = 3;
pub const REST: u8 = 0xBD;
pub const KEYOFF: u8 = 0xBE;
pub const TEMPO: u8 = 0xF;
pub const THIS_VOICE_ONLY: u8 = 0x80;
pub const UNTOUCHED_SONG: &[u8] = b"GTS5";

const IDENT: &[u8; 4] = b"GTS5";
const NAME_BYTES: usize = 32;
const INSTRUMENT_NAME_BYTES: usize = 16;
const ORDERLIST_END: u8 = 0xFF;
const PATTERN_END: u8 = 0xFF;
const EDITOR_INFO: u8 = 0x1F;
const PAN: u8 = 0x9A;
const REST_IS_KEYOFF: u8 = 0x9B;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GoatSong {
    pub name: String,
    pub author: String,
    pub copyright: String,
    pub subtunes: Vec<[Orderlist; VOICES]>,
    pub instruments: Vec<GoatInstrument>,
    pub wave_table: GoatTable,
    pub pulse_table: GoatTable,
    pub filter_table: GoatTable,
    pub speed_table: GoatTable,
    pub patterns: Vec<Vec<PatternRow>>,
    pub editor_info: Option<EditorInfo>,
    pub pans: Option<Vec<u8>>,
    pub rest_is_keyoff: Option<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Orderlist {
    pub entries: Vec<u8>,
    pub restart: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GoatInstrument {
    pub attack_decay: u8,
    pub sustain_release: u8,
    pub wave_pointer: u8,
    pub pulse_pointer: u8,
    pub filter_pointer: u8,
    pub vibrato_parameter: u8,
    pub vibrato_delay: u8,
    pub gate_timer: u8,
    pub first_wave: u8,
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GoatTable {
    pub rows: Vec<(u8, u8)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PatternRow {
    pub note: u8,
    pub instrument: u8,
    pub command: u8,
    pub data: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EditorInfo {
    pub fine_vibrato: u8,
    pub optimize_pulse: u8,
    pub optimize_realtime: u8,
    pub ntsc: u8,
    pub sid_model: u8,
    pub hard_restart_adsr: u32,
    pub multiplier: u32,
    pub sid_voices: u32,
    pub stereo_mode: u8,
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn byte(&mut self) -> u8 {
        let byte = self.bytes[self.at];
        self.at += 1;
        byte
    }

    fn take(&mut self, count: usize) -> &'a [u8] {
        let taken = &self.bytes[self.at..self.at + count];
        self.at += count;
        taken
    }

    fn u32(&mut self) -> u32 {
        u32::from_le_bytes(self.take(4).try_into().unwrap())
    }

    fn text(&mut self, count: usize) -> String {
        let field = self.take(count);
        let end = field.iter().position(|byte| *byte == 0).unwrap_or(count);
        String::from_utf8(field[..end].to_vec()).unwrap()
    }

    fn at_end(&self) -> bool {
        self.at == self.bytes.len()
    }

    fn orderlist(&mut self) -> Orderlist {
        let length = usize::from(self.byte());
        let listed = self.take(length + 1);
        assert_eq!(
            listed[length - 1],
            ORDERLIST_END,
            "orderlist without its end"
        );
        Orderlist {
            entries: listed[..length - 1].to_vec(),
            restart: listed[length],
        }
    }

    fn instrument(&mut self) -> GoatInstrument {
        GoatInstrument {
            attack_decay: self.byte(),
            sustain_release: self.byte(),
            wave_pointer: self.byte(),
            pulse_pointer: self.byte(),
            filter_pointer: self.byte(),
            vibrato_parameter: self.byte(),
            vibrato_delay: self.byte(),
            gate_timer: self.byte(),
            first_wave: self.byte(),
            name: self.text(INSTRUMENT_NAME_BYTES),
        }
    }

    fn table(&mut self) -> GoatTable {
        let length = usize::from(self.byte());
        let left = self.take(length);
        let right = self.take(length);
        GoatTable {
            rows: left.iter().copied().zip(right.iter().copied()).collect(),
        }
    }

    fn pattern(&mut self) -> Vec<PatternRow> {
        let length = usize::from(self.byte());
        let mut rows: Vec<PatternRow> = self
            .take(length * 4)
            .chunks(4)
            .map(|row| PatternRow {
                note: row[0],
                instrument: row[1],
                command: row[2],
                data: row[3],
            })
            .collect();
        let end = rows.pop().expect("pattern without its end row");
        assert_eq!(end.note, PATTERN_END, "pattern without its end row");
        rows
    }

    fn editor_info(&mut self) -> EditorInfo {
        EditorInfo {
            fine_vibrato: self.byte(),
            optimize_pulse: self.byte(),
            optimize_realtime: self.byte(),
            ntsc: self.byte(),
            sid_model: self.byte(),
            hard_restart_adsr: self.u32(),
            multiplier: self.u32(),
            sid_voices: self.u32(),
            stereo_mode: self.byte(),
        }
    }
}

pub fn read_song(bytes: &[u8]) -> GoatSong {
    let mut reader = Reader { bytes, at: 0 };
    assert_eq!(reader.take(4), IDENT, "not a GTS5 song");
    let name = reader.text(NAME_BYTES);
    let author = reader.text(NAME_BYTES);
    let copyright = reader.text(NAME_BYTES);
    let subtune_count = reader.byte();
    let subtunes = (0..subtune_count)
        .map(|_| std::array::from_fn(|_| reader.orderlist()))
        .collect();
    let instrument_count = reader.byte();
    let instruments = (0..instrument_count).map(|_| reader.instrument()).collect();
    let wave_table = reader.table();
    let pulse_table = reader.table();
    let filter_table = reader.table();
    let speed_table = reader.table();
    let pattern_count = reader.byte();
    let patterns = (0..pattern_count).map(|_| reader.pattern()).collect();
    let mut song = GoatSong {
        name,
        author,
        copyright,
        subtunes,
        instruments,
        wave_table,
        pulse_table,
        filter_table,
        speed_table,
        patterns,
        editor_info: None,
        pans: None,
        rest_is_keyoff: None,
    };
    while !reader.at_end() {
        match reader.byte() {
            EDITOR_INFO => song.editor_info = Some(reader.editor_info()),
            PAN => song.pans = Some(reader.take(usize::from(instrument_count)).to_vec()),
            REST_IS_KEYOFF => song.rest_is_keyoff = Some(reader.byte()),
            block => panic!("unknown block {block:#04x}"),
        }
    }
    song
}

impl GoatSong {
    pub fn voice_patterns(&self, subtune: usize, voice: usize) -> Vec<&[PatternRow]> {
        self.subtunes[subtune][voice]
            .entries
            .iter()
            .map(|entry| &self.patterns[usize::from(*entry)][..])
            .collect()
    }
}

pub fn row(note: u8, instrument: u8, command: u8, data: u8) -> PatternRow {
    PatternRow {
        note,
        instrument,
        command,
        data,
    }
}

pub fn with_c64_target(mut project: Project, path: &str) -> App {
    project.set_c64_target(Some(C64Target {
        path: path.to_owned(),
        hash: Some(c64_target_hash(UNTOUCHED_SONG)),
    }));
    App::with_project(project)
}

pub fn c64_export_over(app: &mut App, current: &[u8]) -> Vec<FileRequest> {
    app.apply(Action::C64Export);
    let requests = app.take_file_requests();
    let [FileRequest::ReadBytes { path }] = &requests[..] else {
        panic!("expected one read, got {requests:?}");
    };
    app.receive_file(FileResponse::BytesRead {
        path: path.clone(),
        contents: current.to_vec(),
    });
    app.take_file_requests()
}

pub fn c64_export_requests(app: &mut App) -> Vec<FileRequest> {
    c64_export_over(app, UNTOUCHED_SONG)
}

pub fn c64_export_into(app: &mut App, current: &[u8]) -> Vec<u8> {
    let requests = c64_export_over(app, current);
    let [FileRequest::WriteBytes { path, contents }] = &requests[..] else {
        panic!("expected one write, got {requests:?}");
    };
    assert_eq!(*path, in_folder(SONG_NAME));
    app.receive_file(FileResponse::Written { path: path.clone() });
    contents.clone()
}

pub fn c64_export(app: &mut App) -> Vec<u8> {
    c64_export_into(app, UNTOUCHED_SONG)
}

pub fn exported_song(project: Project) -> GoatSong {
    let mut app = with_c64_target(project, SONG_NAME);
    read_song(&c64_export(&mut app))
}

pub fn exported_in_app(project: Project) -> App {
    let mut app = with_c64_target(project, SONG_NAME);
    c64_export(&mut app);
    app
}

pub fn log_items(app: &App) -> Vec<String> {
    let mut items: Vec<String> = Vec::new();
    for row in 1..layout::RIGHT_SLOT.rows {
        let line = pane_text(app, layout::RIGHT_SLOT, row);
        let line = line.trim();
        if let Some(text) = ["ERR ", "WRN "]
            .iter()
            .find_map(|severity| line.strip_prefix(severity))
        {
            items.push(text.trim().to_owned());
        } else if let Some(item) = items.last_mut().filter(|_| !line.is_empty()) {
            item.push(' ');
            item.push_str(line);
        }
    }
    items
}
