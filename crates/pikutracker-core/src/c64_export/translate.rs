use super::goat_song::{EditorInfo, GoatSong, Orderlist, PatternRow, VOICES};
use super::instruments::{InstrumentTable, Voicing, VoicingUses};
use crate::cart::{CartNote, SFX_NOTES, Sfx};
use crate::export::{CompiledPattern, CompiledSong};
use crate::project::{Project, SongPlace};

const FIRST_NOTE: u8 = 0x60;
const PITCH_OFFSET: u8 = 24;
const REST: u8 = 0xBD;
const KEYOFF: u8 = 0xBE;
const NO_COMMAND: u8 = 0;
const TEMPO_COMMAND: u8 = 0xF;
const THIS_VOICE_ONLY: u8 = 0x80;
const FASTEST_TEMPO: u8 = 3;
const SLOWEST_TEMPO: u8 = 127;
const NO_INSTRUMENT_CHANGE: u8 = 0;
const SONG_NAME_CHARACTERS: usize = 31;
const UNWRITABLE_CHARACTER: char = '?';

const NTSC_TWICE_A_FRAME: EditorInfo = EditorInfo {
    optimize_pulse: true,
    optimize_realtime: true,
    ntsc: true,
    sid_model: SID_6581,
    hard_restart_adsr: 0x0F00,
    multiplier: 2,
};
const SID_6581: u8 = 0;

pub(super) fn goat_song(
    project: &Project,
    song: &CompiledSong,
    name: &str,
) -> (GoatSong, InstrumentTable) {
    let mut patterns: Vec<Vec<VoiceRow>> = Vec::new();
    let mut uses = VoicingUses::default();
    let mut orderlists: [Vec<u8>; VOICES] = Default::default();
    for pattern in &song.patterns {
        let Some(chain_row) = pattern.chain_row else {
            continue;
        };
        let ticks = project.chain_row_ticks(chain_row.song_row, chain_row.entry);
        for (voice, orderlist) in orderlists.iter_mut().enumerate() {
            let rows = voice_rows(song, pattern, voice, ticks, &mut uses);
            let index = patterns
                .iter()
                .position(|known| *known == rows)
                .unwrap_or_else(|| {
                    patterns.push(rows);
                    patterns.len() - 1
                });
            orderlist.push(u8::try_from(index).expect("pattern numbers fit a byte"));
        }
    }
    let instruments = InstrumentTable::new(&uses);
    let goat_song = GoatSong {
        name: song_name(name),
        subtunes: vec![orderlists.map(|entries| Orderlist {
            entries,
            restart: 0,
        })],
        instruments: instruments.instruments(),
        wave_table: instruments.wave_table(),
        pulse_table: instruments.pulse_table(),
        speed_table: Vec::new(),
        patterns: patterns
            .iter()
            .map(|rows| rows.iter().map(|row| row.written(&instruments)).collect())
            .collect(),
        editor_info: NTSC_TWICE_A_FRAME,
    };
    (goat_song, instruments)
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
    uses: &mut VoicingUses,
) -> Vec<VoiceRow> {
    match (pattern.sfx[voice], pattern.chain_row) {
        (Some(index), Some(chain_row)) => {
            let compiled = &song.sfx[index];
            let origin = compiled
                .origins
                .iter()
                .find(|origin| origin.chain_row == chain_row && origin.track == voice)
                .expect("an SFX plays where it was compiled from");
            let sfx = Sfx::new(&compiled.bytes);
            let speed = u32::from(sfx.speed()).max(1);
            let rows = ticks.div_ceil(speed) as usize;
            let notes = (0..rows)
                .map(|row| played_step(sfx, row).map(|step| (sfx.note(step), origin.place(step))));
            pattern_rows(notes, sfx.speed(), uses)
        }
        _ => {
            let speed = silent_speed(song, pattern, ticks);
            let rows = (ticks / u32::from(speed)) as usize;
            pattern_rows((0..rows).map(|_| None), speed, uses)
        }
    }
}

fn silent_speed(song: &CompiledSong, pattern: &CompiledPattern, ticks: u32) -> u8 {
    pattern
        .sfx
        .iter()
        .flatten()
        .map(|index| Sfx::new(&song.sfx[*index].bytes).speed().max(1))
        .find(|speed| ticks.is_multiple_of(u32::from(*speed)))
        .unwrap_or(1)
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
    notes: impl Iterator<Item = Option<(CartNote, SongPlace)>>,
    speed: u8,
    uses: &mut VoicingUses,
) -> Vec<VoiceRow> {
    let mut sounding: Option<u8> = None;
    let mut rows: Vec<VoiceRow> = notes
        .enumerate()
        .map(|(index, played)| {
            let note = played.map(|(note, _)| note);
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
            sounding = note.map(|note| note.pitch);
            row
        })
        .collect();
    if let Some(first) = rows.first_mut() {
        first.command = TEMPO_COMMAND;
        first.data = THIS_VOICE_ONLY | speed.clamp(FASTEST_TEMPO, SLOWEST_TEMPO);
    }
    rows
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
