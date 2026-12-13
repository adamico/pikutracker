mod effects;
mod goat_song;
mod instruments;
mod limits;
mod losses;
mod sfx_instrument;
mod timing;
mod translate;

pub use limits::C64Overflow;
pub use losses::{C64Loss, CustomInstrumentLoss, InstrumentPart};

use crate::export::{self, ExportFailure};
use crate::project::Project;
use goat_song::SONG_HEADER;
use sha1::{Digest, Sha1};

pub const GOATTRACKER_SONG_EXTENSION: &str = ".sng";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct C64Exported {
    pub goat_song_bytes: Vec<u8>,
    pub losses: Vec<C64Loss>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum C64ExportError {
    Refused(Vec<ExportFailure>),
    TooBig(Vec<C64Overflow>),
}

pub fn is_goattracker_song(bytes: &[u8]) -> bool {
    bytes.starts_with(SONG_HEADER)
}

pub fn c64_target_hash(bytes: &[u8]) -> String {
    Sha1::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub fn export(project: &Project, song_name: &str) -> Result<C64Exported, C64ExportError> {
    export::fits_a_new_cart(project).map_err(C64ExportError::Refused)?;
    let tunes = project.tunes();
    if tunes.is_empty() {
        return Err(C64ExportError::Refused(vec![ExportFailure::EmptySong]));
    }
    if let Some(overflow) = limits::too_many_tunes(&tunes) {
        return Err(C64ExportError::TooBig(vec![overflow]));
    }
    let songs = tunes
        .iter()
        .map(|tune| export::compile(project, tune.rows()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(C64ExportError::Refused)?;
    let translated = translate::goat_song(project, &songs, song_name);
    let overflows = limits::overflows(&translated, &tunes);
    if !overflows.is_empty() {
        return Err(C64ExportError::TooBig(overflows));
    }
    Ok(C64Exported {
        goat_song_bytes: translated.song.to_bytes(),
        losses: losses::losses(
            project,
            &songs,
            &translated.lost_effects,
            &translated.held_volumes,
            translated.instruments.losses(),
        ),
    })
}
