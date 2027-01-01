mod arpeggio;
mod effects;
mod filtered_instrument;
mod held_notes;
mod instruments;
mod levels;
mod losses;
mod lua;
mod names;
mod noise;
mod played;
mod row_marks;
mod sample_kind;
mod samples;
mod slices;
mod slides;
mod song;
mod split;
mod steps;
mod timing;
mod tune_list;
mod volume_change;
mod wav;

pub use losses::NekomataLoss;
pub use names::file_prefix;

use crate::export::ExportFailure;
use crate::project::Project;
use filtered_instrument::FilteredInstrument;
use slices::{SlicedProject, Slices};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub const MAIN_FILE: &str = "main.lua";
pub const INSTRUMENTS_FOLDER: &str = "instruments";
pub const SAMPLES_FOLDER: &str = "sfx";
const SONGS_FOLDER: &str = "songs";
const LUA_EXTENSION: &str = "lua";
const SAMPLE_EXTENSION: &str = "wav";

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
pub struct NekomataSample {
    pub path: PathBuf,
    pub contents: Vec<u8>,
}

impl NekomataSample {
    fn of_instrument(
        prefix: &str,
        project: &Project,
        sampled: FilteredInstrument,
        slices: &Slices,
    ) -> Self {
        Self {
            path: Path::new(SAMPLES_FOLDER)
                .join(names::sample_name(prefix, project, sampled))
                .with_extension(SAMPLE_EXTENSION),
            contents: samples::sample(project, sampled, slices),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NekomataExported {
    pub songs: Vec<NekomataFile>,
    pub tune_list: Option<NekomataFile>,
    pub instruments: Vec<NekomataFile>,
    pub samples: Vec<NekomataSample>,
    pub losses: Vec<NekomataLoss>,
}

pub fn refusals(project: &Project) -> Vec<ExportFailure> {
    if project.tunes().is_empty() && project.loose_phrases().is_empty() {
        vec![ExportFailure::NothingToExport]
    } else {
        Vec::new()
    }
}

pub fn export(project: &Project, prefix: &str) -> NekomataExported {
    let tunes = project.tunes();
    let slices = Slices::of(project, &tunes);
    let sounds = SlicedProject {
        project,
        slices: &slices,
        spare_instrument: played::spare_instrument(project, &tunes),
    };
    let mut songs = Vec::new();
    let mut tune_list = None;
    let mut played_instruments = BTreeSet::new();
    let mut losses = Vec::new();
    let mut tune_list_losses = Vec::new();
    if !tunes.is_empty() {
        let written = song::nekomata_song(sounds, &tunes, prefix);
        let listed = tune_list::listed_tunes(project, &tunes);
        songs.push(NekomataFile::new(SONGS_FOLDER, prefix, written.contents));
        tune_list = Some(NekomataFile::in_top_folder(
            &names::tune_list_name(prefix),
            tune_list::tune_list(&listed, &written.tune_rows),
        ));
        losses.extend(losses::song_losses(project, &tunes, &written.out_of_time));
        tune_list_losses = losses::tune_list_losses(&listed);
        played_instruments.extend(written.instruments);
    }
    for phrase in project.loose_phrases() {
        let written = song::loose_phrase_song(sounds, phrase, prefix);
        songs.push(NekomataFile::new(
            SONGS_FOLDER,
            &names::loose_phrase_song_name(prefix, phrase),
            written.contents,
        ));
        losses.extend(losses::loose_phrase_losses(
            project,
            phrase,
            &written.out_of_time,
        ));
        played_instruments.extend(written.instruments);
    }
    losses.extend(losses::custom_instrument_losses(
        project,
        &played_instruments,
    ));
    losses.extend(tune_list_losses);
    let sampled: BTreeSet<FilteredInstrument> = played_instruments
        .iter()
        .map(|instrument| instrument.undampened())
        .collect();
    let samples = sampled
        .into_iter()
        .map(|sampled| NekomataSample::of_instrument(prefix, project, sampled, &slices))
        .collect();
    let instruments = played_instruments
        .into_iter()
        .map(|instrument| {
            NekomataFile::new(
                INSTRUMENTS_FOLDER,
                &names::instrument_file_name(prefix, project, instrument),
                instruments::instrument_file(project, instrument, prefix),
            )
        })
        .collect();
    NekomataExported {
        songs,
        tune_list,
        instruments,
        samples,
        losses,
    }
}
