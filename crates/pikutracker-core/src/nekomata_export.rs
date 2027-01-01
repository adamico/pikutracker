mod effects;
mod fade;
mod instruments;
mod losses;
mod lua;
mod names;
mod played;
mod row_marks;
mod song;
mod split;
mod steps;
mod timing;
mod tune_list;

pub use losses::NekomataLoss;
pub use names::file_prefix;

use crate::export::ExportFailure;
use crate::project::Project;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub const MAIN_FILE: &str = "main.lua";
pub const INSTRUMENTS_FOLDER: &str = "instruments";
const SONGS_FOLDER: &str = "songs";
const LUA_EXTENSION: &str = "lua";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NekomataFile {
    pub path: PathBuf,
    pub contents: String,
}

impl NekomataFile {
    fn new(folder: &str, name: &str, contents: String) -> Self {
        Self {
            path: Path::new(folder).join(name).with_extension(LUA_EXTENSION),
            contents,
        }
    }

    fn in_top_folder(name: &str, contents: String) -> Self {
        Self {
            path: Path::new(name).with_extension(LUA_EXTENSION),
            contents,
        }
    }

    pub fn file_name(&self) -> String {
        self.path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NekomataExported {
    pub songs: Vec<NekomataFile>,
    pub tune_list: Option<NekomataFile>,
    pub instruments: Vec<NekomataFile>,
    pub losses: Vec<NekomataLoss>,
}

pub fn export(project: &Project, prefix: &str) -> Result<NekomataExported, Vec<ExportFailure>> {
    let tunes = project.tunes();
    if tunes.is_empty() && project.loose_phrases().is_empty() {
        return Err(vec![ExportFailure::NothingToExport]);
    }
    let mut songs = Vec::new();
    let mut tune_list = None;
    let mut played_instruments = BTreeSet::new();
    let mut losses = Vec::new();
    let mut tune_list_losses = Vec::new();
    if !tunes.is_empty() {
        let written = song::nekomata_song(project, &tunes, prefix);
        let listed = tune_list::listed_tunes(project, &tunes);
        songs.push(NekomataFile::new(SONGS_FOLDER, prefix, written.contents));
        tune_list = Some(NekomataFile::in_top_folder(
            &names::tune_list_name(prefix),
            tune_list::tune_list(&listed, &written.tune_rows),
        ));
        losses.extend(losses::song_losses(project, &tunes));
        tune_list_losses = losses::tune_list_losses(&listed);
        played_instruments.extend(written.instruments);
    }
    for phrase in project.loose_phrases() {
        let written = song::loose_phrase_song(project, phrase, prefix);
        songs.push(NekomataFile::new(
            SONGS_FOLDER,
            &names::loose_phrase_song_name(prefix, phrase),
            written.contents,
        ));
        losses.extend(losses::loose_phrase_losses(project, phrase));
        played_instruments.extend(written.instruments);
    }
    losses.extend(losses::stand_in_losses(project, &played_instruments));
    losses.extend(tune_list_losses);
    let instruments = played_instruments
        .into_iter()
        .map(|instrument| {
            NekomataFile::new(
                INSTRUMENTS_FOLDER,
                &names::instrument_file_name(prefix, project, instrument),
                instruments::instrument_file(project, instrument),
            )
        })
        .collect();
    Ok(NekomataExported {
        songs,
        tune_list,
        instruments,
        losses,
    })
}
