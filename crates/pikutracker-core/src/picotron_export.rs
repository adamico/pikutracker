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
use crate::project::Project;

pub const PICOTRON_CART_EXTENSION: &str = ".p64";
pub const MUSIC_FOLDER: &str = "sfx/";
const MUSIC_FILE_EXTENSION: &str = ".sfx";
const MUSIC_FILE_METADATA: &str = "pod";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PicotronExported {
    pub cart_bytes: Vec<u8>,
    pub music_files: Vec<String>,
    pub losses: Vec<PicotronLoss>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PicotronExportError {
    Refused(Vec<ExportFailure>),
    UnreadableCart(PicotronCartError),
}

pub fn music_file_path(tune_number: usize) -> String {
    format!("{MUSIC_FOLDER}{tune_number}{MUSIC_FILE_EXTENSION}")
}

pub fn export(project: &Project, original: &[u8]) -> Result<PicotronExported, PicotronExportError> {
    let last_row = project
        .last_played_song_row()
        .ok_or_else(|| PicotronExportError::Refused(vec![ExportFailure::EmptySong]))?;
    let song = export::compile(project, 0..=last_row).map_err(PicotronExportError::Refused)?;
    let mut cart = PicotronCart::read(original).map_err(PicotronExportError::UnreadableCart)?;
    let mut found_losses = Vec::new();
    let path = music_file_path(1);
    let mut image = music_image(&song);
    losses::place_placeholders(&mut image, &song, project);
    losses::add_losses(&mut found_losses, &song, project);
    let file = image.to_music_file(MUSIC_FILE_METADATA);
    cart.set_section(Section::binary(&path, &file));
    Ok(PicotronExported {
        cart_bytes: cart.write(),
        music_files: vec![path],
        losses: found_losses,
    })
}
