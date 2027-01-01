use super::filtered_instrument::FilteredInstrument;
use super::instruments;
use super::lua::{Lua, plain_data_file};
use super::names::{chain_name, fallback_chain_name, instrument_file_name, phrase_copy_name};
use super::played::{chain_rows, entry_on};
use super::row_marks;
use super::split::Split;
use super::steps::{self, Ending};
use super::timing::Tempo;
use crate::project::{ChainRowPlace, PhraseId, Project, SongRowMarks, TRACKS, Tune};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

const HEADER: &str =
    "Nekomata song written by pikutracker's Nekomata Export; the next Export replaces it.";
const INSTRUMENT_MODULE: &str = "instruments";

pub(super) struct WrittenSong {
    pub(super) contents: String,
    pub(super) tune_rows: Vec<usize>,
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
}

impl PhraseCopy {
    fn in_chain_row(project: &Project, phrase: PhraseId, row_ticks: u32) -> Self {
        let played = project.phrase(phrase);
        let cut = (played.loops() && played.ticks() > row_ticks).then(|| {
            match Split::of(played).whole_nekomata_steps(row_ticks) {
                0 => Cut::ToTicks(row_ticks),
                nekomata_steps => Cut::ToNekomataSteps(nekomata_steps),
            }
        });
        Self { phrase, cut }
    }

    fn name(self) -> String {
        phrase_copy_name(self.phrase, self.cut)
    }

    fn written(self, project: &Project, tempo: Tempo) -> steps::WrittenPhrase {
        let phrase = project.phrase(self.phrase);
        let split = Split::of(phrase);
        let steps_per_beat = tempo.steps_per_beat(u32::from(phrase.speed())) * split.parts() as f64;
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
        steps::phrase(project, phrase, split, length, steps_per_beat, ending)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Cell {
    copy: PhraseCopy,
    transpose: i8,
}

impl Cell {
    fn chain_lua(self) -> Lua {
        let phrase = Lua::text(self.copy.name());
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

fn nekomata_rows(project: &Project, tunes: &[Tune]) -> NekomataRows {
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
                        copy: PhraseCopy::in_chain_row(project, played.phrase, played.row_ticks),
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

fn chain_names(cells: impl Iterator<Item = Cell>) -> HashMap<Cell, String> {
    let mut names = HashMap::new();
    let mut fallbacks = 0;
    for cell in cells {
        names.entry(cell).or_insert_with(|| {
            chain_name(&cell.copy.name(), cell.transpose).unwrap_or_else(|| {
                fallbacks += 1;
                fallback_chain_name(fallbacks)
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

pub(super) fn nekomata_song(project: &Project, tunes: &[Tune], prefix: &str) -> WrittenSong {
    let NekomataRows {
        cells,
        marks,
        tune_rows,
    } = nekomata_rows(project, tunes);
    let (contents, instruments) = song_of_rows(
        project,
        prefix,
        Tempo::for_song(project, tunes),
        &cells,
        &marks,
    );
    WrittenSong {
        contents,
        tune_rows,
        instruments,
    }
}

pub(super) fn loose_phrase_song(project: &Project, phrase: PhraseId, prefix: &str) -> WrittenSong {
    let played = project.phrase(phrase);
    let mut cells: Cells = [None; TRACKS];
    cells[0] = Some(Cell {
        copy: PhraseCopy { phrase, cut: None },
        transpose: 0,
    });
    let marks = SongRowMarks {
        loop_back: played.loops(),
        ..SongRowMarks::default()
    };
    let (contents, instruments) = song_of_rows(
        project,
        prefix,
        Tempo::for_phrase(played.speed()),
        &[cells],
        &[marks],
    );
    WrittenSong {
        contents,
        tune_rows: Vec::new(),
        instruments,
    }
}

fn song_of_rows(
    project: &Project,
    prefix: &str,
    tempo: Tempo,
    rows: &[Cells],
    marks: &[SongRowMarks],
) -> (String, BTreeSet<FilteredInstrument>) {
    let placed = || rows.iter().flatten().flatten().copied();
    let copies: HashSet<PhraseCopy> = placed().map(|cell| cell.copy).collect();
    let mut instruments = BTreeSet::new();
    let phrases: BTreeMap<String, Lua> = copies
        .into_iter()
        .map(|copy| {
            let written = copy.written(project, tempo);
            instruments.extend(written.instruments);
            (copy.name(), written.lua)
        })
        .collect();
    let chain_names = chain_names(placed());
    let chains: BTreeMap<&str, Lua> = chain_names
        .iter()
        .map(|(cell, name)| (name.as_str(), cell.chain_lua()))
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
    (plain_data_file(HEADER, &song), instruments)
}
