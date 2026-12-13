use super::goat_song::{GoatSong, PatternRow};
use super::translate::{REST, Translated};
use crate::project::{PhraseId, SongPlace, Track, Tune};
use std::fmt;

pub(super) const MAX_SUBTUNES: usize = 32;
const MAX_PATTERNS: usize = 208;
const MAX_PATTERN_ROWS: usize = 128;
const MAX_PACKED_BYTES: usize = 256;
const MAX_ORDERLIST_STEPS: usize = 254;
pub(super) const MAX_TABLE_ROWS: usize = 255;
const MAX_PACKED_RESTS: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum C64Overflow {
    Tunes {
        tunes: usize,
        first_row_left_out: usize,
    },
    PatternRows {
        phrase: PhraseId,
        place: SongPlace,
        rows: usize,
    },
    PackedBytes {
        phrase: PhraseId,
        place: SongPlace,
        bytes: usize,
    },
    Patterns {
        patterns: usize,
    },
    OrderlistSteps {
        tune: usize,
        first_row: usize,
        steps: usize,
    },
    TableRows {
        table: &'static str,
        rows: usize,
    },
}

impl fmt::Display for C64Overflow {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Tunes { tunes, .. } => write!(
                formatter,
                "THE SONG HAS {tunes} TUNES, GOATTRACKER HOLDS {MAX_SUBTUNES} SUBTUNES"
            ),
            Self::PatternRows {
                phrase,
                place,
                rows,
            } => write!(
                formatter,
                "PHRASE {:02X} ON T{} NEEDS {rows} ROWS, A GOATTRACKER PATTERN HOLDS {MAX_PATTERN_ROWS}",
                phrase.number(),
                Track::from_index(place.track).number()
            ),
            Self::PackedBytes {
                phrase,
                place,
                bytes,
            } => write!(
                formatter,
                "PHRASE {:02X} ON T{} PACKS INTO {bytes} BYTES, A GOATTRACKER PATTERN HOLDS {MAX_PACKED_BYTES}",
                phrase.number(),
                Track::from_index(place.track).number()
            ),
            Self::Patterns { patterns } => write!(
                formatter,
                "THE SONG NEEDS {patterns} GOATTRACKER PATTERNS, GOATTRACKER HOLDS {MAX_PATTERNS}"
            ),
            Self::OrderlistSteps { tune, steps, .. } => write!(
                formatter,
                "TUNE {tune} NEEDS {steps} STEPS, A GOATTRACKER ORDERLIST HOLDS {MAX_ORDERLIST_STEPS}"
            ),
            Self::TableRows { table, rows } => write!(
                formatter,
                "THE SONG NEEDS {rows} {table} ROWS, GOATTRACKER HOLDS {MAX_TABLE_ROWS}"
            ),
        }
    }
}

pub(super) fn too_many_tunes(tunes: &[Tune]) -> Option<C64Overflow> {
    tunes.get(MAX_SUBTUNES).map(|left_out| C64Overflow::Tunes {
        tunes: tunes.len(),
        first_row_left_out: left_out.first_row(),
    })
}

pub(super) fn overflows(translated: &Translated, tunes: &[Tune]) -> Vec<C64Overflow> {
    let song = &translated.song;
    let mut overflows = Vec::new();
    for (rows, played_by) in song.patterns.iter().zip(&translated.played_by) {
        let Some(origin) = played_by else {
            continue;
        };
        let (phrase, place) = (origin.phrase, origin.place(0));
        if rows.len() > MAX_PATTERN_ROWS {
            overflows.push(C64Overflow::PatternRows {
                phrase,
                place,
                rows: rows.len(),
            });
        } else if packed_bytes(rows) > MAX_PACKED_BYTES {
            overflows.push(C64Overflow::PackedBytes {
                phrase,
                place,
                bytes: packed_bytes(rows),
            });
        }
    }
    if song.patterns.len() > MAX_PATTERNS {
        overflows.push(C64Overflow::Patterns {
            patterns: song.patterns.len(),
        });
    }
    for (subtune, tune) in song.subtunes.iter().zip(tunes) {
        let steps = subtune[0].entries.len();
        if steps > MAX_ORDERLIST_STEPS {
            overflows.push(C64Overflow::OrderlistSteps {
                tune: tune.number(),
                first_row: tune.first_row(),
                steps,
            });
        }
    }
    overflows.extend(table_overflows(song));
    overflows
}

fn table_overflows(song: &GoatSong) -> impl Iterator<Item = C64Overflow> {
    [
        ("WAVETABLE", song.wave_table.len()),
        ("PULSETABLE", song.pulse_table.len()),
        ("SPEEDTABLE", song.speed_table.len()),
    ]
    .into_iter()
    .filter(|(_, rows)| *rows > MAX_TABLE_ROWS)
    .map(|(table, rows)| C64Overflow::TableRows { table, rows })
}

fn packed_bytes(rows: &[PatternRow]) -> usize {
    let mut bytes = 0;
    let mut instrument = None;
    let mut command = None;
    let mut rests: usize = 0;
    for (index, row) in rows.iter().enumerate() {
        let changes_instrument = row.instrument != 0 && instrument != Some(row.instrument);
        let changes_command = command != Some((row.command, row.data));
        if row.instrument != 0 {
            instrument = Some(row.instrument);
        }
        if index > 0 && row.note == REST && !changes_instrument && !changes_command {
            rests += 1;
            continue;
        }
        bytes += rests.div_ceil(MAX_PACKED_RESTS);
        rests = 0;
        if changes_instrument {
            bytes += 1;
        }
        if changes_command {
            command = Some((row.command, row.data));
            bytes += if row.command == 0 { 1 } else { 2 };
        }
        if row.note != REST || !changes_command {
            bytes += 1;
        }
    }
    bytes + rests.div_ceil(MAX_PACKED_RESTS)
}
