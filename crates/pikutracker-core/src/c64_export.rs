mod goat_song;
mod instruments;
mod losses;
mod translate;

pub use losses::C64Loss;

use crate::export::{self, ExportFailure};
use crate::project::Project;
use goat_song::SONG_HEADER;
use sha1::{Digest, Sha1};

pub const C64_SONG_EXTENSION: &str = ".sng";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct C64Exported {
    pub song_bytes: Vec<u8>,
    pub losses: Vec<C64Loss>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum C64ExportError {
    Refused(Vec<ExportFailure>),
}

pub fn is_goattracker_song(bytes: &[u8]) -> bool {
    bytes.starts_with(SONG_HEADER)
}

pub fn song_hash(bytes: &[u8]) -> String {
    Sha1::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub fn export(project: &Project, song_name: &str) -> Result<C64Exported, C64ExportError> {
    export::fits_a_new_cart(project).map_err(C64ExportError::Refused)?;
    let last_row = project
        .last_played_song_row()
        .ok_or_else(|| C64ExportError::Refused(vec![ExportFailure::EmptySong]))?;
    let song = export::compile(project, 0..=last_row).map_err(C64ExportError::Refused)?;
    let (goat_song, instruments) = translate::goat_song(project, &song, song_name);
    Ok(C64Exported {
        song_bytes: goat_song.to_bytes(),
        losses: losses::losses(project, &song, instruments.losses()),
    })
}
