use super::song::{NekomataSong, TimedStep};
use super::{Disk, GAME, in_game, log_items, nekomata_export_into, opened};
use crate::picotron_support::{STOP, mark, project_playing};
use pikutracker_core::app::App;
use pikutracker_core::project::{ChainEntry, ChainId, PhraseId, Project, Step};

pub const SONG: &str = "songs/song.lua";

pub const TRIANGLE: u8 = 0;
pub const SAW: u8 = 2;
pub const SQUARE: u8 = 3;
pub const PULSE: u8 = 4;
pub const NOISE: u8 = 6;
pub const PHASER: u8 = 7;
pub const LOUDEST: u8 = 7;

pub const NONE: u8 = 0;
pub const SLIDE: u8 = 1;
pub const VIBRATO: u8 = 2;
pub const DROP: u8 = 3;
pub const FADE_IN: u8 = 4;
pub const FADE_OUT: u8 = 5;
pub const ARP_FAST: u8 = 6;
pub const ARP_SLOW: u8 = 7;

pub const NEKOMATA_TICKS_PER_STEP: f64 = 6.0;
pub const LAST_HOP_TARGET: u8 = 0xFE;

const PITCH_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];
const OCTAVE_OF_PITCH_0: u8 = 2;

pub fn note_name(pitch: u8) -> String {
    format!(
        "{}{}",
        PITCH_NAMES[usize::from(pitch % 12)],
        pitch / 12 + OCTAVE_OF_PITCH_0
    )
}

pub fn one_phrase(speed: i32, steps: &[Step]) -> Project {
    let mut project = project_playing(&[(0, steps)], &[[Some(0), None, None, None]]);
    let phrase = project.phrase_mut(PhraseId::new(0));
    phrase.set_length(steps.len() as i32);
    phrase.set_speed(speed);
    mark(&mut project, 0, STOP);
    project
}

pub fn looping(mut project: Project, start: i32, end: i32) -> Project {
    project.phrase_mut(PhraseId::new(0)).set_loop(start, end);
    project
}

pub fn transposed(mut project: Project, semitones: i32) -> Project {
    if let Some(entry) = project.chain_mut(ChainId::new(0)).entry_mut(0) {
        entry.set_transpose(semitones);
    }
    project
}

pub fn played_again_transposed(mut project: Project, semitones: i32) -> Project {
    let mut entry = ChainEntry::new(PhraseId::new(0));
    entry.set_transpose(semitones);
    *project.chain_mut(ChainId::new(0)).entry_mut(1) = Some(entry);
    project
}

pub fn beside_a_row_of(mut project: Project, speed: i32, steps: i32) -> Project {
    let ruler = PhraseId::new(1);
    let phrase = project.phrase_mut(ruler);
    phrase.set_speed(speed);
    phrase.set_length(steps);
    *project.chain_mut(ChainId::new(1)).entry_mut(0) = Some(ChainEntry::new(ruler));
    project.set_song_cell(0, 1, Some(ChainId::new(1)));
    project
}

pub fn exported_in_app(project: &Project) -> (App, Disk) {
    let mut disk = Disk::nekomata_project();
    let mut app = opened(project, "song.ptrk", &mut disk);
    nekomata_export_into(&mut app, &mut disk, GAME);
    (app, disk)
}

pub fn exported_without_a_loss(project: &Project) -> Disk {
    let (mut app, disk) = exported_in_app(project);
    assert_eq!(log_items(&mut app), Vec::<String>::new());
    disk
}

pub fn song_in(disk: &Disk) -> NekomataSong {
    disk.song(&in_game(SONG))
}

pub fn argument(step: &TimedStep, command: &str) -> Option<u8> {
    let digits = step
        .commands
        .iter()
        .find_map(|written| written.strip_prefix(command))?;
    Some(u8::from_str_radix(digits, 16).unwrap())
}
