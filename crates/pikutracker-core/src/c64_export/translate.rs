use super::goat_song::{EditorInfo, GoatSong, Orderlist, PatternRow, VOICES};
use super::instruments::{InstrumentTable, Voicing, VoicingUses};
use super::sfx_instrument::custom_sounds;
use super::timing::{FASTEST_TEMPO, TimedRow, timed_rows};
use crate::cart::{CartNote, SFX_NOTES, Sfx};
use crate::export::{CompiledPattern, CompiledSong, SfxOrigin};
use crate::project::{Project, SongPlace};

const FIRST_NOTE: u8 = 0x60;
const PITCH_OFFSET: u8 = 24;
pub(super) const REST: u8 = 0xBD;
const KEYOFF: u8 = 0xBE;
const NO_COMMAND: u8 = 0;
const TEMPO_COMMAND: u8 = 0xF;
const THIS_VOICE_ONLY: u8 = 0x80;
const NO_INSTRUMENT_CHANGE: u8 = 0;
const SONG_NAME_CHARACTERS: usize = 31;
const UNWRITABLE_CHARACTER: char = '?';

const SILENCE: VoiceRow = VoiceRow {
    note: KEYOFF,
    voicing: None,
    command: TEMPO_COMMAND,
    data: THIS_VOICE_ONLY | FASTEST_TEMPO,
};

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
    pub(super) instruments: InstrumentTable,
    pub(super) played_by: Vec<Option<SfxOrigin>>,
}

#[derive(Default)]
struct Patterns {
    rows: Vec<Vec<VoiceRow>>,
    played_by: Vec<Option<SfxOrigin>>,
    uses: VoicingUses,
}

impl Patterns {
    fn number(&mut self, rows: Vec<VoiceRow>, played_by: Option<&SfxOrigin>) -> u8 {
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
    let instruments = InstrumentTable::new(&patterns.uses, &custom_sounds(project, songs));
    Translated {
        song: GoatSong {
            name: song_name(name),
            subtunes,
            instruments: instruments.instruments(),
            wave_table: instruments.wave_table(),
            pulse_table: instruments.pulse_table(),
            speed_table: Vec::new(),
            patterns: patterns
                .rows
                .iter()
                .map(|rows| rows.iter().map(|row| row.written(&instruments)).collect())
                .collect(),
            editor_info: NTSC_TWICE_A_FRAME,
        },
        instruments,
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
            let played_by = pattern.sfx[voice].and_then(|index| {
                song.sfx[index]
                    .origins
                    .iter()
                    .find(|origin| origin.chain_row == chain_row && origin.track == voice)
            });
            let rows = voice_rows(song, pattern, voice, played_by, ticks, &mut patterns.uses);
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
    played_by: Option<&SfxOrigin>,
    ticks: u32,
    uses: &mut VoicingUses,
) -> Vec<VoiceRow> {
    match (pattern.sfx[voice], played_by) {
        (Some(index), Some(origin)) => {
            let sfx = Sfx::new(&song.sfx[index].bytes);
            let notes =
                |step| played_step(sfx, step).map(|step| (sfx.note(step), origin.place(step)));
            pattern_rows(&timed_rows(sfx.speed(), ticks), notes, uses)
        }
        _ => pattern_rows(
            &timed_rows(grid_speed(song, pattern), ticks),
            |_| None,
            uses,
        ),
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

fn played_step(sfx: Sfx, row: usize) -> Option<usize> {
    let (start, end) = (usize::from(sfx.loop_start()), usize::from(sfx.loop_end()));
    let index = if start < end && row >= end {
        start + (row - start) % (end - start)
    } else {
        row
    };
    if index >= SFX_NOTES || index >= sfx.played_length() {
        return None;
    }
    Some(index).filter(|index| sfx.note(*index).volume > 0)
}

fn pattern_rows(
    timed: &[TimedRow],
    note_at: impl Fn(usize) -> Option<(CartNote, SongPlace)>,
    uses: &mut VoicingUses,
) -> Vec<VoiceRow> {
    let mut sounding: Option<u8> = None;
    let mut tempo = None;
    timed
        .iter()
        .enumerate()
        .map(|(index, timed)| {
            let mut row = match timed.step.map(&note_at) {
                None => quiet_row(REST),
                Some(played) => {
                    let row = match played {
                        Some((note, _)) if sounding == Some(note.pitch) => quiet_row(REST),
                        Some((note, place)) => {
                            let voicing = Voicing::of(note);
                            uses.record(voicing, place);
                            VoiceRow {
                                note: FIRST_NOTE + PITCH_OFFSET + note.pitch,
                                voicing: Some(voicing),
                                command: NO_COMMAND,
                                data: 0,
                            }
                        }
                        None if index == 0 || sounding.is_some() => quiet_row(KEYOFF),
                        None => quiet_row(REST),
                    };
                    sounding = played.map(|(note, _)| note.pitch);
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct VoiceRow {
    note: u8,
    voicing: Option<Voicing>,
    command: u8,
    data: u8,
}

impl VoiceRow {
    fn written(self, instruments: &InstrumentTable) -> PatternRow {
        PatternRow {
            note: self.note,
            instrument: self
                .voicing
                .map_or(NO_INSTRUMENT_CHANGE, |voicing| instruments.number(voicing)),
            command: self.command,
            data: self.data,
        }
    }
}

const fn quiet_row(note: u8) -> VoiceRow {
    VoiceRow {
        note,
        voicing: None,
        command: NO_COMMAND,
        data: 0,
    }
}
