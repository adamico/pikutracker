mod goat_song;
mod losses;
mod timing;
mod translate;

pub use losses::C64Loss;

use crate::export::{self, ExportFailure};
use crate::project::Project;
use goat_song::SONG_HEADER;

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

pub fn export(project: &Project, song_name: &str) -> Result<C64Exported, C64ExportError> {
    export::fits_a_new_cart(project).map_err(C64ExportError::Refused)?;
    let tunes = project.tunes();
    if tunes.is_empty() {
        return Err(C64ExportError::Refused(vec![ExportFailure::EmptySong]));
    }
    let songs = tunes
        .iter()
        .map(|tune| export::compile(project, tune.rows()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(C64ExportError::Refused)?;
    Ok(C64Exported {
        song_bytes: translate::goat_song(project, &songs, song_name).to_bytes(),
        losses: losses::losses(&songs),
    })
}
