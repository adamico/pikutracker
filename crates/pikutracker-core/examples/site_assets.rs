use pikutracker_core::app::{Action, App};
use pikutracker_core::audio_export;
use pikutracker_core::player::Player;
use pikutracker_core::project::Project;
use pikutracker_core::project_file;
use pikutracker_core::screen::font::glyph;
use pikutracker_core::screen::frame::{Frame, LOGICAL_HEIGHT, LOGICAL_WIDTH};
use pikutracker_core::synth::SAMPLE_RATE;
use std::error::Error;
use std::fmt::Write;
use std::fs::{self, File};
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::time::Duration;

const PICTURED_SECOND: usize = 12;
const NOTICE_LIFETIME: Duration = Duration::from_secs(10);

fn main() -> Result<(), Box<dyn Error>> {
    let site = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../site");
    fs::write(site.join("src/fonts/glyphs.txt"), glyph_rows()?)?;
    for folder in tune_folders(&site.join("tunes"))? {
        let project = project_file::parse(&fs::read_to_string(folder.join("tune.ptrk"))?)
            .map_err(|error| format!("{}: {error:?}", folder.display()))?;
        fs::write(folder.join("tune.ogg"), only_tune(&project, &folder)?)?;
        write_picture(&folder.join("screen.png"), &playing_screen(project))?;
        println!("{}", folder.display());
    }
    Ok(())
}

fn tune_folders(tunes: &Path) -> Result<Vec<PathBuf>, Box<dyn Error>> {
    let mut folders = Vec::new();
    for entry in fs::read_dir(tunes)? {
        let path = entry?.path();
        if path.is_dir() {
            folders.push(path);
        }
    }
    folders.sort();
    Ok(folders)
}

fn only_tune(project: &Project, folder: &Path) -> Result<Vec<u8>, String> {
    let tunes = project.tunes().len();
    if tunes != 1 {
        return Err(format!("{} holds {tunes} Tunes, not 1", folder.display()));
    }
    Ok(audio_export::export(project, "tune")
        .swap_remove(0)
        .contents)
}

fn playing_screen(project: Project) -> Frame {
    let mut app = App::with_project(project);
    app.apply(Action::PlaySongFromCursor);
    let mut player = Player::new();
    for request in app.take_audio_requests() {
        player.handle(request);
    }
    player.render(PICTURED_SECOND * SAMPLE_RATE as usize);
    app.show_playback(&player.report());
    app.advance_time(NOTICE_LIFETIME);
    Frame::from_grid(&app.grid())
}

fn write_picture(path: &Path, frame: &Frame) -> Result<(), Box<dyn Error>> {
    let file = BufWriter::new(File::create(path)?);
    let mut encoder = png::Encoder::new(file, LOGICAL_WIDTH, LOGICAL_HEIGHT);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(frame.rgba())?;
    Ok(())
}

fn glyph_rows() -> Result<String, std::fmt::Error> {
    let mut text = String::new();
    for character in ' '..='~' {
        write!(text, "{}", u32::from(character))?;
        for row in glyph(character) {
            write!(text, " {row}")?;
        }
        text.push('\n');
    }
    Ok(text)
}
