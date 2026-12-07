mod instruments;
mod losses;
mod translate;

pub use instruments::{
    BUILT_IN_INSTRUMENTS, BuiltInInstrument, Detune, Filter, Oscillator, PLACEHOLDER_NOISE_CUTOFF,
    Wavetable, built_in_instrument,
};
pub use losses::PicotronLoss;
pub use translate::music_image;

use crate::export::{self, ExportFailure};
use crate::picotron_cart::{PicotronCart, PicotronCartError, Section};
use crate::project::{OwnedFile, Project};
use std::fmt;

pub const PICOTRON_CART_EXTENSION: &str = ".p64";
pub const MUSIC_FOLDER: &str = "sfx/";
const MUSIC_FILE_EXTENSION: &str = ".sfx";
const MUSIC_FILE_METADATA: &str = "pod";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PicotronExported {
    pub cart_bytes: Vec<u8>,
    pub music_files: Vec<String>,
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
        if let Some(held) = cart.section(path)
            && *held != section
        {
            if !owned.iter().any(|owned| owned.name == *path) {
                not_owned.push(NotOwnedFile {
                    path: path.clone(),
                    tune_number: file.tune_number,
                    tune_first_row: file.tune_first_row,
                });
            } else if !is_unchanged(owned, held) {
                changed_files.push(path.clone());
            }
        }
        owned_files.push(OwnedFile {
            name: path.clone(),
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
        .filter(|owned| !files.iter().any(|file| file.path == owned.name))
    {
        if let Some(held) = cart.section(&leftover.name) {
            if held.hash() != leftover.hash {
                changed_leftovers.push(leftover.name.clone());
            }
            cart.remove_section(&leftover.name);
        }
    }
    Ok(PicotronExported {
        cart_bytes: cart.write(),
        music_files: files.into_iter().map(|file| file.path).collect(),
        losses,
        owned_files,
        changed_files,
        changed_leftovers,
    })
}

fn is_unchanged(owned: &[OwnedFile], held: &Section) -> bool {
    owned
        .iter()
        .any(|file| file.name == held.path() && file.hash == held.hash())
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
    for (index, tune) in tunes.into_iter().enumerate() {
        match export::compile(project, tune.rows()) {
            Ok(song) => {
                let mut image = music_image(&song);
                losses::place_placeholders(&mut image, &song, project);
                losses::add_losses(&mut found_losses, &song, project);
                let tune_number = index + 1;
                files.push(MusicFile {
                    path: music_file_path(tune_number, project.tune_name(tune.first_row())),
                    bytes: image.to_music_file(MUSIC_FILE_METADATA),
                    tune_number,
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
