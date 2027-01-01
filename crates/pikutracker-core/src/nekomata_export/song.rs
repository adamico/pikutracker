use super::filtered_instrument::FilteredInstrument;
use super::instruments;
use super::levels::{self, Levels};
use super::losses::StepsOutOfTime;
use super::lua::{Lua, plain_data_file};
use super::names::{fallback_name, instrument_file_name, phrase_copy_name, transposed_name};
use super::played::{PlayedEntry, chain_rows, entry_on};
use super::prepared_project::PreparedProject;
use super::row_marks;
use super::steps::{self, Ending, PhraseWriting};
use super::timing::Tempo;
use crate::project::{ChainRowPlace, PhraseId, Project, SongRowMarks, TRACKS, Tune};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::hash::Hash;

const HEADER: &str =
    "Nekomata song written by pikutracker's Nekomata Export; the next Export replaces it.";
const INSTRUMENT_MODULE: &str = "instruments";

pub(super) struct WrittenSong {
    pub(super) contents: String,
    pub(super) tune_rows: Vec<usize>,
    pub(super) out_of_time: StepsOutOfTime,
    pub(super) instruments: BTreeSet<FilteredInstrument>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Cut {
    ToNekomataSteps(usize),
    ToTicks(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct PhraseCopy {
    phrase: PhraseId,
    cut: Option<Cut>,
    levels_at: i8,
}

impl PhraseCopy {
    fn whole(project: &Project, phrase: PhraseId, transpose: i8) -> Self {
        let levels_at = if levels::any_follows_pitch(project, project.phrase(phrase)) {
            transpose
        } else {
            0
        };
        Self {
            phrase,
            cut: None,
            levels_at,
        }
    }

    fn in_chain_row(prepared: &PreparedProject<'_>, entry: PlayedEntry) -> Self {
        let PlayedEntry {
            phrase,
            transpose,
            row_ticks,
            ..
        } = entry;
        let project = prepared.project;
        let played = project.phrase(phrase);
        let cut = (played.loops() && played.ticks() > row_ticks).then(|| {
            match prepared
                .splits
                .of_phrase(phrase)
                .whole_nekomata_steps(row_ticks)
            {
                0 => Cut::ToTicks(row_ticks),
                nekomata_steps => Cut::ToNekomataSteps(nekomata_steps),
            }
        });
        Self {
            cut,
            ..Self::whole(project, phrase, transpose)
        }
    }

    fn name_before_transposing(self) -> String {
        phrase_copy_name(self.phrase, self.cut)
    }

    fn name(self) -> Option<String> {
        transposed_name(&self.name_before_transposing(), self.levels_at)
    }

    fn written(self, prepared: &PreparedProject<'_>, tempo: Tempo) -> (steps::WrittenPhrase, f64) {
        let project = prepared.project;
        let phrase = project.phrase(self.phrase);
        let split = prepared.splits.of_phrase(self.phrase);
        let steps_per_beat =
            tempo.steps_per_beat(u32::from(phrase.speed())) * split.shares() as f64;
        let (length, steps_per_beat, ending) = match self.cut {
            Some(Cut::ToNekomataSteps(length)) => {
                let (length, ending) = Ending::of_cut_copy(split, length);
                (length, steps_per_beat, ending)
            }
            Some(Cut::ToTicks(ticks)) => (1, tempo.steps_per_beat(ticks), Ending::Silence),
            None => (
                split.nekomata_steps(phrase.length()),
                steps_per_beat,
                Ending::of(phrase, split),
            ),
        };
        let levels = Levels::at_transpose(project, phrase, self.levels_at);
        let writing = PhraseWriting {
            prepared,
            phrase,
            levels,
            split,
            length,
            ending,
        };
        (writing.written(), steps_per_beat)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Cell {
    copy: PhraseCopy,
    transpose: i8,
}

impl Cell {
    fn chain_name(self) -> Option<String> {
        transposed_name(&self.copy.name_before_transposing(), self.transpose)
    }

    fn chain_lua(self, phrase_name: &str) -> Lua {
        let phrase = Lua::text(phrase_name);
        let entry = match self.transpose {
            0 => phrase,
            semitones => Lua::fields([
                ("phrase", phrase),
                ("transpose", Lua::Number(f64::from(semitones))),
            ]),
        };
        Lua::list(vec![entry])
    }
}

type Cells = [Option<Cell>; TRACKS];

struct NekomataRows {
    cells: Vec<Cells>,
    marks: Vec<SongRowMarks>,
    tune_rows: Vec<usize>,
}

fn nekomata_rows(prepared: &PreparedProject<'_>, tunes: &[Tune]) -> NekomataRows {
    let project = prepared.project;
    let mut rows = Vec::new();
    let mut marks = Vec::new();
    let mut tune_rows = Vec::new();
    for tune in tunes {
        tune_rows.push(rows.len());
        for song_row in tune.rows() {
            let chain_rows: Vec<ChainRowPlace> = chain_rows(project, song_row).collect();
            marks.extend(row_marks::of_chain_rows(
                project,
                song_row,
                chain_rows.len(),
            ));
            for chain_row in chain_rows {
                rows.push(std::array::from_fn(|track| {
                    entry_on(project, chain_row, track).map(|played| Cell {
                        copy: PhraseCopy::in_chain_row(prepared, played),
                        transpose: played.transpose,
                    })
                }));
            }
        }
    }
    NekomataRows {
        cells: rows,
        marks,
        tune_rows,
    }
}

fn names_in_song_order<T: Copy + Eq + Hash>(
    played: impl Iterator<Item = T>,
    name: impl Fn(T) -> Option<String>,
) -> HashMap<T, String> {
    let mut names = HashMap::new();
    let mut fallbacks = 0;
    for item in played {
        names.entry(item).or_insert_with(|| {
            name(item).unwrap_or_else(|| {
                fallbacks += 1;
                fallback_name(fallbacks)
            })
        });
    }
    names
}

fn row_lua(cells: &Cells, marks: SongRowMarks, chain_names: &HashMap<Cell, String>) -> Lua {
    Lua::list(
        cells
            .iter()
            .map(|cell| cell.map_or(Lua::Bool(false), |cell| Lua::text(&chain_names[&cell])))
            .collect(),
    )
    .with_fields(row_marks::lua_fields(marks))
}

pub(super) fn nekomata_song(
    prepared: &PreparedProject<'_>,
    tunes: &[Tune],
    prefix: &str,
) -> WrittenSong {
    let project = prepared.project;
    let NekomataRows {
        cells,
        marks,
        tune_rows,
    } = nekomata_rows(prepared, tunes);
    let written = song_of_rows(
        prepared,
        prefix,
        Tempo::for_song(project, tunes),
        &cells,
        &marks,
    );
    WrittenSong {
        tune_rows,
        ..written
    }
}

pub(super) fn loose_phrase_song(
    prepared: &PreparedProject<'_>,
    phrase: PhraseId,
    prefix: &str,
) -> WrittenSong {
    let project = prepared.project;
    let played = project.phrase(phrase);
    let mut cells: Cells = [None; TRACKS];
    cells[0] = Some(Cell {
        copy: PhraseCopy::whole(project, phrase, 0),
        transpose: 0,
    });
    let marks = SongRowMarks {
        loop_back: played.loops(),
        ..SongRowMarks::default()
    };
    song_of_rows(
        prepared,
        prefix,
        Tempo::for_phrase(played.speed()),
        &[cells],
        &[marks],
    )
}

fn song_of_rows(
    prepared: &PreparedProject<'_>,
    prefix: &str,
    tempo: Tempo,
    rows: &[Cells],
    marks: &[SongRowMarks],
) -> WrittenSong {
    let project = prepared.project;
    let placed = || rows.iter().flatten().flatten().copied();
    let phrase_names = names_in_song_order(placed().map(|cell| cell.copy), PhraseCopy::name);
    let mut instruments = BTreeSet::new();
    let mut out_of_time = StepsOutOfTime::new();
    let phrases: BTreeMap<&str, Lua> = phrase_names
        .iter()
        .map(|(copy, name)| {
            let (written, steps_per_beat) = copy.written(prepared, tempo);
            instruments.extend(&written.instruments);
            let steps = out_of_time.entry(copy.phrase).or_default();
            steps.extend(&written.out_of_time);
            (name.as_str(), written.lua(steps_per_beat))
        })
        .collect();
    let chain_names = names_in_song_order(placed(), Cell::chain_name);
    let chains: BTreeMap<&str, Lua> = chain_names
        .iter()
        .map(|(cell, name)| (name.as_str(), cell.chain_lua(&phrase_names[&cell.copy])))
        .collect();
    let instrument_links: BTreeMap<String, Lua> = instruments
        .iter()
        .map(|&instrument| {
            let module = format!(
                "{INSTRUMENT_MODULE}.{}",
                instrument_file_name(prefix, project, instrument)
            );
            (instruments::key(instrument), Lua::Require(module))
        })
        .collect();
    let song = Lua::fields([
        ("bpm", Lua::Number(tempo.bpm())),
        ("instruments", Lua::fields(instrument_links)),
        ("phrases", Lua::fields(phrases)),
        ("chains", Lua::fields(chains)),
        (
            "rows",
            Lua::list(
                rows.iter()
                    .zip(marks)
                    .map(|(cells, &marks)| row_lua(cells, marks, &chain_names))
                    .collect(),
            ),
        ),
    ]);
    WrittenSong {
        contents: plain_data_file(HEADER, &song),
        tune_rows: Vec::new(),
        out_of_time,
        instruments,
    }
}
