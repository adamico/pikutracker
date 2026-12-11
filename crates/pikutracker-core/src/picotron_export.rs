mod instruments;
mod losses;
mod restarts;
mod sfx_instrument;
mod translate;

pub use instruments::{
    BUILT_IN_INSTRUMENTS, Bend, BuiltInInstrument, ExactTable, Oscillator, Wavetable,
    built_in_instrument,
};
pub(crate) use losses::filter_names;
pub use losses::{InstrumentLoss, LostPart, PicotronLoss};

use crate::export::{self, ExportFailure};
use crate::picotron_cart::{PicotronCart, PicotronCartError, Section};
use crate::project::{OwnedFile, Project};
use sfx_instrument::rebuilt_sfx_instruments;
use std::fmt;
use translate::music_image;

pub const PICOTRON_CART_EXTENSION: &str = ".p64";
pub const MUSIC_FOLDER: &str = "sfx/";
const MUSIC_FILE_EXTENSION: &str = ".sfx";
const MUSIC_FILE_METADATA: &str = "pod";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PicotronExported {
    pub cart_bytes: Vec<u8>,
    pub losses: Vec<PicotronLoss>,
    pub owned_files: Vec<OwnedFile>,
    pub changed_files: Vec<String>,
    pub changed_leftovers: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PicotronExportError {
    Refused(Vec<ExportFailure>),
    NotOwned(Vec<NotOwnedFile>),
    UnreadableCart(PicotronCartError),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotOwnedFile {
    pub path: String,
    pub tune_number: usize,
    pub tune_first_row: usize,
}

impl fmt::Display for NotOwnedFile {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{} IS NOT THIS PROJECT'S: NAME TUNE {} TO WRITE ANOTHER FILE",
            self.path.to_uppercase(),
            self.tune_number
        )
    }
}

pub fn music_file_path(tune_number: usize, tune_name: Option<&str>) -> String {
    match tune_name {
        Some(name) => format!("{MUSIC_FOLDER}{tune_number}_{name}{MUSIC_FILE_EXTENSION}"),
        None => format!("{MUSIC_FOLDER}{tune_number}{MUSIC_FILE_EXTENSION}"),
    }
}

pub fn export(project: &Project, original: &[u8]) -> Result<PicotronExported, PicotronExportError> {
    let (files, losses) = music_files(project).map_err(PicotronExportError::Refused)?;
    let mut cart = PicotronCart::read(original).map_err(PicotronExportError::UnreadableCart)?;
    let owned = project
        .picotron_target()
        .map_or(&[][..], |target| &target.owned_files);
    let mut changed_files = Vec::new();
    let mut not_owned = Vec::new();
    let mut owned_files = Vec::new();
    for file in &files {
        let path = &file.path;
        let section = Section::binary(path, &file.bytes);
        if let Some(in_cart) = cart.section(path)
            && *in_cart != section
        {
            match owned.iter().find(|owned| owned.path == *path) {
                None => not_owned.push(NotOwnedFile {
                    path: path.clone(),
                    tune_number: file.tune_number,
                    tune_first_row: file.tune_first_row,
                }),
                Some(owned) if owned.hash != in_cart.hash() => changed_files.push(path.clone()),
                Some(_) => {}
            }
        }
        owned_files.push(OwnedFile {
            path: path.clone(),
            hash: section.hash(),
        });
        cart.set_section(section);
    }
    if !not_owned.is_empty() {
        return Err(PicotronExportError::NotOwned(not_owned));
    }
    let mut changed_leftovers = Vec::new();
    for leftover in owned
        .iter()
        .filter(|owned| !files.iter().any(|file| file.path == owned.path))
    {
        if let Some(in_cart) = cart.section(&leftover.path) {
            if in_cart.hash() != leftover.hash {
                changed_leftovers.push(leftover.path.clone());
            }
            cart.remove_section(&leftover.path);
        }
    }
    Ok(PicotronExported {
        cart_bytes: cart.write(),
        losses,
        owned_files,
        changed_files,
        changed_leftovers,
    })
}

struct MusicFile {
    path: String,
    bytes: Vec<u8>,
    tune_number: usize,
    tune_first_row: usize,
}

type MusicFiles = (Vec<MusicFile>, Vec<PicotronLoss>);

fn music_files(project: &Project) -> Result<MusicFiles, Vec<ExportFailure>> {
    export::fits_a_new_cart(project)?;
    let tunes = project.tunes();
    if tunes.is_empty() {
        return Err(vec![ExportFailure::EmptySong]);
    }
    let mut files = Vec::new();
    let mut found_losses = Vec::new();
    let mut failures = Vec::new();
    for tune in tunes {
        match export::compile(project, tune.rows()) {
            Ok(song) => {
                let rebuilt = rebuilt_sfx_instruments(&song);
                let (mut image, carried_wraps) = music_image(&song, &rebuilt);
                losses::place_custom_instruments(&mut image, &rebuilt, project);
                let carried_restarts =
                    restarts::carried_restarts(&song, &image, &carried_wraps, &rebuilt, project);
                losses::add_losses(
                    &mut found_losses,
                    &song,
                    &rebuilt,
                    &carried_restarts,
                    project,
                );
                files.push(MusicFile {
                    path: music_file_path(tune.number(), project.tune_name(tune.first_row())),
                    bytes: image.to_music_file(MUSIC_FILE_METADATA),
                    tune_number: tune.number(),
                    tune_first_row: tune.first_row(),
                });
            }
            Err(tune_failures) => failures.extend(tune_failures),
        }
    }
    if failures.is_empty() {
        Ok((files, found_losses))
    } else {
        Err(failures)
    }
}
