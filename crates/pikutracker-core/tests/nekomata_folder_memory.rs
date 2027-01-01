mod nekomata_support;
mod picotron_support;
mod support;

use nekomata_support::projects::SONG;
use nekomata_support::{
    Disk, GAME, USE_THIS_FOLDER, in_folder, in_game, log_items, move_to, nekomata_export_into,
    right_slot_lines,
};
use picotron_support::{note, project_playing};
use pikutracker_core::app::{Action, App, Launch, SettingsContents};
use pikutracker_core::project::Project;
use pikutracker_core::project_file;
use std::path::{Path, PathBuf};

const STATE_FILE: &str = "/state/state.ron";
const SONG_FILE: &str = "song.ptrk";
const OTHER_GAME: &str = "other";

fn one_note_project() -> Project {
    project_playing(&[(0, &[note(12, 2, 5)])], &[[Some(0), None, None, None]])
}

fn state_file() -> PathBuf {
    PathBuf::from(STATE_FILE)
}

fn launched(disk: &mut Disk) -> App {
    let state = match disk.file(&state_file()) {
        Some(text) => SettingsContents::Bytes(text.as_bytes().to_vec()),
        None => SettingsContents::Missing,
    };
    let mut app = App::new();
    app.launch(Launch {
        config_file: None,
        config: SettingsContents::Missing,
        state_file: Some(state_file()),
        state,
        directory: PathBuf::from("."),
    });
    disk.serve(&mut app);
    app
}

fn open(app: &mut App, disk: &mut Disk) {
    app.apply(Action::OpenProject);
    disk.serve(app);
    move_to(app, SONG_FILE);
    app.apply(Action::Confirm);
    disk.serve(app);
}

fn two_games() -> Disk {
    Disk::nekomata_project()
        .with(&in_folder(OTHER_GAME).join("main.lua"), "")
        .with(
            &in_folder(SONG_FILE),
            &project_file::write(&one_note_project()),
        )
}

fn exported_once_then_relaunched(disk: &mut Disk) -> App {
    let mut app = launched(disk);
    open(&mut app, disk);
    nekomata_export_into(&mut app, disk, GAME);
    launched(disk)
}

fn songs_written(disk: &Disk) -> Vec<&Path> {
    disk.written()
        .iter()
        .map(PathBuf::as_path)
        .filter(|path| path.ends_with(SONG))
        .collect()
}

fn export_to_another_folder(app: &mut App, disk: &mut Disk, folder: &str) {
    app.apply(Action::NekomataExportTo);
    disk.serve(app);
    move_to(app, &format!("{folder}/"));
    app.apply(Action::Confirm);
    disk.serve(app);
    move_to(app, USE_THIS_FOLDER);
    app.apply(Action::Confirm);
    disk.serve(app);
}

#[test]
fn after_a_restart_the_next_nekomata_export_writes_to_the_last_folder_without_asking() {
    let mut disk = two_games();
    let mut app = exported_once_then_relaunched(&mut disk);
    let earlier = disk.written().len();

    app.apply(Action::NekomataExport);
    disk.serve(&mut app);

    assert_ne!(right_slot_lines(&app)[0], "NEKOMATA FOLDER");
    let song = in_game(SONG);
    assert!(
        disk.written()[earlier..].contains(&song),
        "{:?}",
        disk.written()
    );
}

#[test]
fn nekomata_export_to_picks_another_folder_which_is_remembered_from_then_on() {
    let mut disk = two_games();
    let mut app = exported_once_then_relaunched(&mut disk);

    export_to_another_folder(&mut app, &mut disk, OTHER_GAME);
    let mut app_after_restart = launched(&mut disk);
    app_after_restart.apply(Action::NekomataExport);
    disk.serve(&mut app_after_restart);

    let other_song = in_folder(OTHER_GAME).join(SONG);
    assert_eq!(
        songs_written(&disk),
        [in_game(SONG).as_path(), &other_song, &other_song]
    );
}

#[test]
fn nekomata_export_to_opens_the_file_list_even_with_a_remembered_folder() {
    let mut disk = two_games();
    let mut app = exported_once_then_relaunched(&mut disk);

    app.apply(Action::NekomataExportTo);
    disk.serve(&mut app);

    assert_eq!(right_slot_lines(&app)[0], "NEKOMATA FOLDER");
}

#[test]
fn a_remembered_folder_that_lost_its_main_lua_is_refused_and_nothing_is_written() {
    let mut disk = two_games();
    let mut app = launched(&mut disk);
    open(&mut app, &mut disk);
    export_to_another_folder(&mut app, &mut disk, OTHER_GAME);
    let mut disk = Disk::nekomata_project()
        .with(&in_folder(OTHER_GAME).join("readme.txt"), "")
        .with(
            &in_folder(SONG_FILE),
            disk.file(&in_folder(SONG_FILE)).unwrap(),
        )
        .with(&state_file(), disk.file(&state_file()).unwrap());
    let mut app = launched(&mut disk);

    app.apply(Action::NekomataExport);
    disk.serve(&mut app);

    assert_eq!(songs_written(&disk), Vec::<&Path>::new());
    assert_eq!(
        log_items(&mut app),
        ["CANNOT USE OTHER: NOT A NEKOMATA PROJECT, IT HAS NO MAIN.LUA"]
    );
}

#[test]
fn a_folder_that_was_refused_is_not_remembered() {
    let mut disk = two_games().with(&in_folder("notes").join("readme.txt"), "");
    let mut app = launched(&mut disk);
    open(&mut app, &mut disk);
    export_to_another_folder(&mut app, &mut disk, "notes");
    let mut app = launched(&mut disk);

    app.apply(Action::NekomataExport);
    disk.serve(&mut app);

    assert_eq!(right_slot_lines(&app)[0], "NEKOMATA FOLDER");
}

#[test]
fn the_export_menu_shows_the_remembered_folder_and_nekomata_export_writes_to_it() {
    let mut disk = two_games();
    let mut app = exported_once_then_relaunched(&mut disk);

    app.apply(Action::ExportMenu);

    let lines = right_slot_lines(&app);
    assert_eq!(lines[5], " NEKOMATA EXPORT     game");
    assert_eq!(lines[6], " NEKOMATA EXPORT TO");

    let earlier = disk.written().len();
    move_to(&mut app, "NEKOMATA EXPORT ");
    app.apply(Action::Confirm);
    disk.serve(&mut app);
    assert!(disk.written()[earlier..].contains(&in_game(SONG)));
}
