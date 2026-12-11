use super::goat_song::{EditorInfo, GoatInstrument, GoatSong, Orderlist, PatternRow, VOICES};
use super::timing::{FASTEST_TEMPO, TimedRow, timed_rows};
use crate::cart::{CartNote, SFX_NOTES, Sfx};
use crate::export::{CompiledPattern, CompiledSong, SfxOrigin};
use crate::project::Project;

const FIRST_NOTE: u8 = 0x60;
const PITCH_OFFSET: u8 = 24;
pub(super) const REST: u8 = 0xBD;
const KEYOFF: u8 = 0xBE;
const NO_COMMAND: u8 = 0;
const TEMPO_COMMAND: u8 = 0xF;
const THIS_VOICE_ONLY: u8 = 0x80;
const NO_INSTRUMENT_CHANGE: u8 = 0;
const TRIANGLE_INSTRUMENT: u8 = 1;
const SONG_NAME_CHARACTERS: usize = 31;
const UNWRITABLE_CHARACTER: char = '?';

const SILENCE: PatternRow = PatternRow {
    note: KEYOFF,
    instrument: NO_INSTRUMENT_CHANGE,
    command: TEMPO_COMMAND,
    data: THIS_VOICE_ONLY | FASTEST_TEMPO,
};

const TRIANGLE: GoatInstrument = GoatInstrument {
    attack_decay: 0x00,
    sustain_release: 0xF0,
    wave_pointer: 1,
    gate_timer: 2,
    first_wave: 0x09,
};
const TRIANGLE_WAVE: [(u8, u8); 2] = [(0x11, 0x00), (0xFF, 0x00)];

const NTSC_TWICE_A_FRAME: EditorInfo = EditorInfo {
    optimize_pulse: true,
    optimize_realtime: true,
    ntsc: true,
    sid_model: SID_6581,
    hard_restart_adsr: 0x0F00,
    multiplier: 2,
};
const SID_6581: u8 = 0;

pub(super) struct Translated {
    pub(super) song: GoatSong,
    pub(super) played_by: Vec<Option<SfxOrigin>>,
}

#[derive(Default)]
struct Patterns {
    rows: Vec<Vec<PatternRow>>,
    played_by: Vec<Option<SfxOrigin>>,
}

impl Patterns {
    fn number(&mut self, rows: Vec<PatternRow>, played_by: Option<&SfxOrigin>) -> u8 {
        let index = self
            .rows
            .iter()
            .position(|known| *known == rows)
            .unwrap_or_else(|| {
                self.rows.push(rows);
                self.played_by.push(played_by.cloned());
                self.rows.len() - 1
            });
        u8::try_from(index).unwrap_or(u8::MAX)
    }
}

pub(super) fn goat_song(project: &Project, songs: &[CompiledSong], name: &str) -> Translated {
    let mut patterns = Patterns::default();
    let subtunes = songs
        .iter()
        .map(|song| subtune(project, song, &mut patterns))
        .collect();
    Translated {
        song: GoatSong {
            name: song_name(name),
            subtunes,
            instruments: vec![TRIANGLE],
            wave_table: TRIANGLE_WAVE.to_vec(),
            pulse_table: Vec::new(),
            speed_table: Vec::new(),
            patterns: patterns.rows,
            editor_info: NTSC_TWICE_A_FRAME,
        },
        played_by: patterns.played_by,
    }
}

fn subtune(project: &Project, song: &CompiledSong, patterns: &mut Patterns) -> [Orderlist; VOICES] {
    let mut orderlists: [Vec<u8>; VOICES] = Default::default();
    let mut restart = 0;
    for pattern in &song.patterns {
        if pattern.marks.loop_start {
            restart = orderlists[0].len();
        }
        let Some(chain_row) = pattern.chain_row else {
            continue;
        };
        let ticks = project.chain_row_ticks(chain_row.song_row, chain_row.entry);
        for (voice, orderlist) in orderlists.iter_mut().enumerate() {
            let rows = voice_rows(song, pattern, voice, ticks);
            let played_by = pattern.sfx[voice].and_then(|index| {
                song.sfx[index]
                    .origins
                    .iter()
                    .find(|origin| origin.chain_row == chain_row && origin.track == voice)
            });
            orderlist.push(patterns.number(rows, played_by));
        }
    }
    let loops_back = song
        .patterns
        .last()
        .is_some_and(|pattern| pattern.marks.loop_back && !pattern.marks.stop);
    if !loops_back {
        restart = orderlists[0].len();
        let silence = patterns.number(vec![SILENCE], None);
        for orderlist in &mut orderlists {
            orderlist.push(silence);
        }
    }
    let restart = u8::try_from(restart)
        .ok()
        .filter(|step| usize::from(*step) < orderlists[0].len())
        .unwrap_or(0);
    orderlists.map(|entries| Orderlist { entries, restart })
}

fn song_name(name: &str) -> String {
    name.chars()
        .map(|ch| {
            if ch.is_ascii_graphic() || ch == ' ' {
                ch
            } else {
                UNWRITABLE_CHARACTER
            }
        })
        .take(SONG_NAME_CHARACTERS)
        .collect()
}

fn voice_rows(
    song: &CompiledSong,
    pattern: &CompiledPattern,
    voice: usize,
    ticks: u32,
) -> Vec<PatternRow> {
    match pattern.sfx[voice] {
        Some(index) => {
            let sfx = Sfx::new(&song.sfx[index].bytes);
            pattern_rows(&timed_rows(sfx.speed(), ticks), |step| {
                played_note(sfx, step)
            })
        }
        None => pattern_rows(&timed_rows(grid_speed(song, pattern), ticks), |_| None),
    }
}

fn grid_speed(song: &CompiledSong, pattern: &CompiledPattern) -> u8 {
    pattern
        .sfx
        .iter()
        .flatten()
        .map(|index| Sfx::new(&song.sfx[*index].bytes).speed())
        .next()
        .unwrap_or(FASTEST_TEMPO)
}

fn played_note(sfx: Sfx, row: usize) -> Option<CartNote> {
    let (start, end) = (usize::from(sfx.loop_start()), usize::from(sfx.loop_end()));
    let index = if start < end && row >= end {
        start + (row - start) % (end - start)
    } else {
        row
    };
    if index >= SFX_NOTES || index >= sfx.played_length() {
        return None;
    }
    Some(sfx.note(index)).filter(|note| note.volume > 0)
}

fn pattern_rows(
    timed: &[TimedRow],
    note_at: impl Fn(usize) -> Option<CartNote>,
) -> Vec<PatternRow> {
    let mut sounding: Option<u8> = None;
    let mut tempo = None;
    timed
        .iter()
        .enumerate()
        .map(|(index, timed)| {
            let mut row = match timed.step.map(&note_at) {
                None => quiet_row(REST),
                Some(note) => {
                    let row = match note {
                        Some(note) if sounding == Some(note.pitch) => quiet_row(REST),
                        Some(note) => PatternRow {
                            note: FIRST_NOTE + PITCH_OFFSET + note.pitch,
                            instrument: TRIANGLE_INSTRUMENT,
                            command: NO_COMMAND,
                            data: 0,
                        },
                        None if index == 0 || sounding.is_some() => quiet_row(KEYOFF),
                        None => quiet_row(REST),
                    };
                    sounding = note.map(|note| note.pitch);
                    row
                }
            };
            if tempo != Some(timed.tempo) {
                tempo = Some(timed.tempo);
                row.command = TEMPO_COMMAND;
                row.data = THIS_VOICE_ONLY | timed.tempo;
            }
            row
        })
        .collect()
}

const fn quiet_row(note: u8) -> PatternRow {
    PatternRow {
        note,
        instrument: NO_INSTRUMENT_CHANGE,
        command: NO_COMMAND,
        data: 0,
    }
}
