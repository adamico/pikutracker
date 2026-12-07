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
    UnreadableCart(PicotronCartError),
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
    let mut owned_files = Vec::new();
    for (path, file) in &files {
        let section = Section::binary(path, file);
        if let Some(held) = cart.section(path)
            && *held != section
            && !is_unchanged(owned, held)
        {
            changed_files.push(path.clone());
        }
        owned_files.push(OwnedFile {
            name: path.clone(),
            hash: section.hash(),
        });
        cart.set_section(section);
    }
    let mut changed_leftovers = Vec::new();
    for leftover in owned
        .iter()
        .filter(|file| !files.iter().any(|(path, _)| *path == file.name))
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
        music_files: files.into_iter().map(|(path, _)| path).collect(),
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

type MusicFiles = (Vec<(String, Vec<u8>)>, Vec<PicotronLoss>);

fn music_files(project: &Project) -> Result<MusicFiles, Vec<ExportFailure>> {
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
                files.push((
                    music_file_path(index + 1, project.tune_name(tune.first_row())),
                    image.to_music_file(MUSIC_FILE_METADATA),
                ));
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
