use super::instruments;
use super::lua::{Lua, plain_data_file};
use super::names::{instrument_file_name, phrase_name};
use super::row_marks;
use super::steps;
use super::timing::Tempo;
use crate::project::{PhraseId, Project, SongRowMarks, TRACKS, Tune};
use std::collections::{BTreeMap, BTreeSet};

const HEADER: &str =
    "Song file written by pikutracker's Nekomata Export; the next Export replaces it.";
const INSTRUMENT_MODULE: &str = "instruments";

pub(super) struct WrittenSong {
    pub(super) contents: String,
    pub(super) tune_rows: Vec<usize>,
    pub(super) instruments: BTreeSet<u8>,
}

type Cells = [Option<PhraseId>; TRACKS];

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
            let chain_rows: Vec<usize> = project.played_chain_rows(song_row).collect();
            marks.extend(row_marks::of_chain_rows(
                project,
                song_row,
                chain_rows.len(),
            ));
            for chain_row in chain_rows {
                rows.push(std::array::from_fn(|track| {
                    project
                        .chain_row_entry(song_row, track, chain_row)
                        .map(|entry| entry.phrase())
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

fn row_lua(cells: &Cells, marks: SongRowMarks) -> Lua {
    Lua::list(
        cells
            .iter()
            .map(|cell| cell.map_or(Lua::Bool(false), |phrase| Lua::text(phrase_name(phrase))))
            .collect(),
    )
    .with_fields(row_marks::lua_fields(marks))
}

pub(super) fn nekomata_song(project: &Project, tunes: &[Tune], prefix: &str) -> WrittenSong {
    let NekomataRows {
        cells: rows,
        marks,
        tune_rows,
    } = nekomata_rows(project, tunes);
    let placed = || rows.iter().flatten().flatten().copied();
    let tempo = Tempo::for_steps_played(placed().map(|phrase| {
        let phrase = project.phrase(phrase);
        (phrase.speed(), phrase.length())
    }));
    let used: Vec<PhraseId> = placed()
        .map(PhraseId::number)
        .collect::<BTreeSet<u8>>()
        .into_iter()
        .map(PhraseId::new)
        .collect();
    let mut instruments = BTreeSet::new();
    let phrases: Vec<(String, Lua)> = used
        .iter()
        .map(|&id| {
            let phrase = project.phrase(id);
            let written = steps::phrase(phrase, tempo.steps_per_beat(phrase.speed()));
            instruments.extend(written.instruments);
            (phrase_name(id), written.lua)
        })
        .collect();
    let chains = used
        .iter()
        .map(|&id| (phrase_name(id), Lua::list(vec![Lua::text(phrase_name(id))])));
    let instrument_links: BTreeMap<&str, Lua> = instruments
        .iter()
        .map(|&instrument| {
            let module = format!(
                "{INSTRUMENT_MODULE}.{}",
                instrument_file_name(prefix, instrument)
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
                    .zip(&marks)
                    .map(|(cells, &marks)| row_lua(cells, marks))
                    .collect(),
            ),
        ),
    ]);
    WrittenSong {
        contents: plain_data_file(HEADER, &song),
        tune_rows,
        instruments,
    }
}
