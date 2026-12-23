mod c64_support;
mod picotron_support;
mod support;

use c64_support::{
    SONG_NAME, UNTOUCHED_SONG, c64_export, c64_export_into, c64_export_over, with_c64_target,
};
use picotron_support::{CART_NAME, in_folder, note, one_write, project_playing, type_name};
use pikutracker_core::app::{Action, App, Direction, DirectoryEntry, FileRequest, FileResponse};
use pikutracker_core::project::{C64Target, Claim, PicotronTarget, Project, TargetCart};
use pikutracker_core::project_file;
use std::path::PathBuf;
use support::status_line;

const FIXTURE_V1: &str = include_str!("fixtures/project_v1.ptrk");
const FIXTURE_V2: &str = include_str!("fixtures/project_v2.ptrk");

fn one_note_project() -> Project {
    project_playing(&[(0, &[note(12, 2, 5)])], &[[Some(0), None, None, None]])
}

fn exported_once() -> (App, Vec<u8>) {
    let mut app = with_c64_target(one_note_project(), SONG_NAME);
    let song = c64_export(&mut app);
    (app, song)
}

fn edited(song: &[u8]) -> Vec<u8> {
    let mut edited = song.to_vec();
    edited.extend_from_slice(b"edited in goattracker");
    edited
}

fn status(app: &App) -> String {
    status_line(app).trim_end().to_owned()
}

fn listed(app: &mut App, directory: PathBuf, entries: &[(&str, bool)]) {
    assert_eq!(
        app.take_file_requests(),
        [FileRequest::List {
            directory: directory.clone()
        }]
    );
    app.receive_file(FileResponse::Listed {
        directory,
        entries: entries
            .iter()
            .map(|(name, is_directory)| DirectoryEntry {
                name: (*name).to_owned(),
                is_directory: *is_directory,
            })
            .collect(),
    });
}

fn reading(app: &mut App, action: Action) -> Vec<FileRequest> {
    app.apply(action);
    app.take_file_requests()
}

#[test]
fn after_c64_export_the_c64_target_holds_a_hash_of_the_written_goattracker_song() {
    let (app, _) = exported_once();

    let target = app.project().c64_target().unwrap();
    assert_eq!(target.path, SONG_NAME);
    assert!(target.hash.is_some());
}

#[test]
fn the_c64_target_and_its_hash_survive_a_save_and_reload() {
    let (app, _) = exported_once();

    let reloaded = project_file::parse(&project_file::write(app.project())).unwrap();

    assert_eq!(reloaded.c64_target(), app.project().c64_target());
}

#[test]
fn project_files_written_before_c64_export_open_with_no_c64_target() {
    for fixture in [FIXTURE_V1, FIXTURE_V2] {
        assert_eq!(project_file::parse(fixture).unwrap().c64_target(), None);
    }
}

#[test]
fn saving_into_another_folder_keeps_the_c64_target_pointing_at_the_same_goattracker_song() {
    let (mut app, _) = exported_once();
    let hash = app.project().c64_target().unwrap().hash.clone();

    app.apply(Action::SaveAs);
    listed(&mut app, PathBuf::from("."), &[("songs", true)]);
    app.apply(Action::Move(Direction::Down));
    app.apply(Action::Move(Direction::Down));
    app.apply(Action::Confirm);
    listed(&mut app, in_folder("songs"), &[]);
    type_name(&mut app, "s");
    app.apply(Action::Confirm);
    let requests = app.take_file_requests();
    let [FileRequest::Write { path, contents }] = &requests[..] else {
        panic!("expected one write, got {requests:?}");
    };
    app.receive_file(FileResponse::Written { path: path.clone() });

    let saved = project_file::parse(contents).unwrap();
    assert_eq!(
        saved.c64_target(),
        Some(&C64Target {
            path: "../music.sng".to_owned(),
            hash,
        })
    );
    assert!(!app.has_unsaved_changes());
}

#[test]
fn picking_a_c64_target_marks_the_project_changed_and_undo_leaves_it() {
    let mut app = App::with_project(one_note_project());
    app.apply(Action::C64Export);
    listed(&mut app, PathBuf::from("."), &[(SONG_NAME, false)]);
    app.apply(Action::Move(Direction::Down));
    app.apply(Action::Move(Direction::Down));
    app.apply(Action::Confirm);
    app.take_file_requests();
    app.receive_file(FileResponse::BytesRead {
        path: in_folder(SONG_NAME),
        contents: UNTOUCHED_SONG.to_vec(),
    });
    app.apply(Action::Confirm);
    let (path, _) = one_write(&mut app);
    app.receive_file(FileResponse::Written { path });

    assert!(app.has_unsaved_changes());
    app.apply(Action::Undo);
    assert_eq!(app.project().c64_target().unwrap().path, SONG_NAME);
    assert!(status_line(&app).contains("NOTHING TO UNDO"));
}

#[test]
fn exporting_again_into_the_goattracker_song_it_wrote_asks_nothing() {
    let (mut app, song) = exported_once();

    let again = c64_export_into(&mut app, &song);

    assert_eq!(again, song);
}

#[test]
fn a_c64_target_changed_outside_the_tracker_asks_before_it_is_overwritten() {
    let (mut app, song) = exported_once();

    let requests = c64_export_over(&mut app, &edited(&song));

    assert_eq!(requests, []);
    assert_eq!(
        status(&app),
        "MUSIC.SNG CHANGED  ENTER OVERWRITE  ESC CANCEL"
    );
}

#[test]
fn a_c64_target_with_no_hash_asks_before_it_is_overwritten() {
    let mut project = one_note_project();
    project.set_c64_target(Some(C64Target {
        path: SONG_NAME.to_owned(),
        hash: None,
    }));
    let mut app = App::with_project(project);

    let requests = c64_export_over(&mut app, UNTOUCHED_SONG);

    assert_eq!(requests, []);
    assert_eq!(
        status(&app),
        "MUSIC.SNG EXISTS  ENTER OVERWRITE  ESC CANCEL"
    );
}

#[test]
fn enter_overwrites_the_changed_c64_target_and_takes_its_new_hash() {
    let (mut app, song) = exported_once();
    let hash = app.project().c64_target().unwrap().hash.clone();
    c64_export_over(&mut app, &edited(&song));

    app.apply(Action::Confirm);

    let (path, written) = one_write(&mut app);
    assert_eq!(path, in_folder(SONG_NAME));
    assert_eq!(written, song);
    app.receive_file(FileResponse::Written { path });
    assert_eq!(app.project().c64_target().unwrap().hash, hash);
    assert_eq!(c64_export_over(&mut app, &edited(&song)), []);
}

#[test]
fn esc_leaves_the_changed_goattracker_song_and_the_c64_target_alone() {
    let (mut app, song) = exported_once();
    let target = app.project().c64_target().cloned();
    c64_export_over(&mut app, &edited(&song));

    app.apply(Action::Cancel);

    assert_eq!(app.take_file_requests(), []);
    assert_eq!(app.project().c64_target().cloned(), target);
}

#[test]
fn a_failed_write_keeps_the_hash_of_the_goattracker_song_written_before() {
    let (app, song) = exported_once();
    let target = app.project().c64_target().cloned();
    let mut changed = project_playing(&[(0, &[note(13, 2, 5)])], &[[Some(0), None, None, None]]);
    changed.set_c64_target(target.clone());
    let mut app = App::with_project(changed);
    let requests = c64_export_over(&mut app, &song);
    let [FileRequest::WriteBytes { path, .. }] = &requests[..] else {
        panic!("expected one write, got {requests:?}");
    };

    app.receive_file(FileResponse::Failed {
        path: path.clone(),
        reason: "disk full".to_owned(),
    });

    assert!(status(&app).contains("CANNOT EXPORT TO MUSIC.SNG: DISK FULL"));
    assert_eq!(app.project().c64_target().cloned(), target);
}

#[test]
fn a_missing_c64_target_is_reported_and_nothing_is_written() {
    let (mut app, _) = exported_once();
    app.apply(Action::C64Export);
    app.take_file_requests();

    app.receive_file(FileResponse::Missing {
        path: in_folder(SONG_NAME),
    });

    assert_eq!(app.take_file_requests(), []);
    assert!(status(&app).contains("CANNOT EXPORT TO MUSIC.SNG: NOT FOUND"));
}

#[test]
fn a_project_holds_all_three_targets_and_each_export_reads_its_own() {
    let mut project = one_note_project();
    project.set_target_cart(Some(TargetCart {
        path: "game.p8".to_owned(),
        claim: Claim::default(),
        claimed_bytes_hash: None,
    }));
    project.set_picotron_target(Some(PicotronTarget {
        path: CART_NAME.to_owned(),
        owned_files: Vec::new(),
    }));
    project.set_c64_target(Some(C64Target {
        path: SONG_NAME.to_owned(),
        hash: None,
    }));
    let reloaded = project_file::parse(&project_file::write(&project)).unwrap();
    assert_eq!(reloaded, project);
    let mut app = App::with_project(reloaded);

    let read = |path: &str| {
        vec![FileRequest::ReadBytes {
            path: in_folder(path),
        }]
    };
    assert_eq!(reading(&mut app, Action::Pico8Export), read("game.p8"));
    assert_eq!(reading(&mut app, Action::PicotronExport), read(CART_NAME));
    assert_eq!(reading(&mut app, Action::C64Export), read(SONG_NAME));
}
