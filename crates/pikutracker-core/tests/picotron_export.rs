mod picotron_support;
mod support;

use picotron_support::{
    CART_NAME, MUSIC_FILE, PICOTUNES, answer_listing, exported, in_folder, music_image,
    new_picotron_cart, new_picotron_cart_write, note, one_write, picotron_export,
    picotron_export_requests, project_playing, type_name, with_target,
};
use pikutracker_core::app::layout;
use pikutracker_core::app::{
    Action, App, Direction, DirectoryEntry, FileRequest, FileResponse, KeyContext,
};
use pikutracker_core::keymap::{KeyHint, Keymap, Preset, Trigger};
use pikutracker_core::picotron_cart::{PicotronCart, PicotronRow};
use pikutracker_core::project::{PhraseId, PicotronTarget, Project};
use pikutracker_core::project_file;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use support::{pane_text, status_line};

fn key_names(keymap: &Keymap, action: Action) -> Vec<String> {
    keymap
        .triggers_for(action, KeyContext::Navigation)
        .iter()
        .map(Trigger::to_string)
        .collect()
}

#[test]
fn picotron_export_has_a_key_in_both_presets_beside_cart_export() {
    for keymap in [Keymap::pc_tracker(), Keymap::m8_style()] {
        assert_eq!(key_names(&keymap, Action::PicotronExport), ["^SHIFT+E"]);
        assert_eq!(key_names(&keymap, Action::Export), ["^E"]);
    }
}

#[test]
fn the_picotron_export_hint_names_the_key_rebound_in_config_ron() {
    let keys = BTreeMap::from([("PicotronExport".to_owned(), "Ctrl+P".to_owned())]);
    let (keymap, problems) = Keymap::rebound(Preset::PcTracker, &keys);
    assert_eq!(problems, []);

    let hint = keymap.hint_line(
        KeyContext::Navigation,
        &[KeyHint::named(&Action::PicotronExport)],
    );

    assert_eq!(hint, "^P PICOTRON EXPORT");
}

fn right_slot(app: &App, line: usize) -> String {
    pane_text(app, layout::RIGHT_SLOT, line)
}

fn one_note_project() -> Project {
    project_playing(&[(0, &[note(12, 2, 5)])], &[[Some(0), None, None, None]])
}

fn without_a_target() -> App {
    App::with_project(one_note_project())
}

#[test]
fn without_a_picotron_target_picotron_export_lists_the_picotron_carts() {
    let mut app = without_a_target();

    app.apply(Action::PicotronExport);
    answer_listing(&mut app, &["b.p64", "game.p8", "notes.txt", "a.p64"]);

    assert_eq!(right_slot(&app, 0), "PICOTRON TARGET");
    assert_eq!(right_slot(&app, 2), ">NAME _");
    assert_eq!(right_slot(&app, 3), " ../");
    assert_eq!(right_slot(&app, 4), " a.p64");
    assert_eq!(right_slot(&app, 5), " b.p64");
    assert_eq!(right_slot(&app, 6), "");
}

#[test]
fn a_typed_name_writes_a_new_picotron_cart_before_it_becomes_the_target() {
    let mut app = without_a_target();

    let (path, contents) = new_picotron_cart_write(&mut app, "tune");

    assert_eq!(path, in_folder("tune.p64"));
    assert_eq!(contents, new_picotron_cart());
    assert_eq!(app.project().picotron_target(), None);

    app.receive_file(FileResponse::Written { path: path.clone() });

    assert_eq!(app.project().picotron_target().unwrap().path, "tune.p64");
    let (path, contents) = one_write(&mut app);
    assert_eq!(path, in_folder("tune.p64"));
    let cart = PicotronCart::read(&contents).unwrap();
    let paths: Vec<&str> = cart
        .sections()
        .iter()
        .map(|section| section.path())
        .collect();
    assert_eq!(paths, ["gfx/", "map/", "sfx/", "main.lua", MUSIC_FILE]);
    app.receive_file(FileResponse::Written { path });
    assert!(status_line(&app).starts_with("EXPORTED TO TUNE.P64: 1 FILE."));
}

#[test]
fn a_failed_new_picotron_cart_leaves_no_picotron_target() {
    let mut app = without_a_target();
    let (path, _) = new_picotron_cart_write(&mut app, "tune");

    app.receive_file(FileResponse::Failed {
        path,
        reason: "disk full".to_owned(),
    });

    assert_eq!(app.project().picotron_target(), None);
    assert!(app.take_file_requests().is_empty());
    assert!(status_line(&app).contains("CANNOT CREATE TUNE.P64: DISK FULL"));
}

#[test]
fn an_existing_picotron_cart_picked_in_the_list_becomes_the_target_and_is_exported_into() {
    let mut app = without_a_target();
    app.apply(Action::PicotronExport);
    answer_listing(&mut app, &[CART_NAME]);

    app.apply(Action::Move(Direction::Down));
    app.apply(Action::Move(Direction::Down));
    app.apply(Action::Confirm);
    assert_eq!(
        app.take_file_requests(),
        [FileRequest::ReadBytes {
            path: in_folder(CART_NAME)
        }]
    );
    app.receive_file(FileResponse::BytesRead {
        path: in_folder(CART_NAME),
        contents: PICOTUNES.to_vec(),
    });

    assert_eq!(app.project().picotron_target().unwrap().path, CART_NAME);
    let (path, contents) = one_write(&mut app);
    assert_eq!(path, in_folder(CART_NAME));
    assert!(
        PicotronCart::read(&contents)
            .unwrap()
            .section(MUSIC_FILE)
            .is_some()
    );
}

#[test]
fn the_name_of_an_existing_picotron_cart_picks_it_without_writing() {
    let mut app = without_a_target();
    app.apply(Action::PicotronExport);
    answer_listing(&mut app, &[CART_NAME]);

    type_name(&mut app, "MUSIC");
    app.apply(Action::Confirm);

    assert_eq!(
        app.take_file_requests(),
        [FileRequest::ReadBytes {
            path: in_folder(CART_NAME)
        }]
    );
}

#[test]
fn a_picked_file_that_is_not_a_picotron_cart_is_refused() {
    let mut app = without_a_target();
    app.apply(Action::PicotronExport);
    answer_listing(&mut app, &[CART_NAME]);
    app.apply(Action::Move(Direction::Down));
    app.apply(Action::Move(Direction::Down));
    app.apply(Action::Confirm);
    app.take_file_requests();

    app.receive_file(FileResponse::BytesRead {
        path: in_folder(CART_NAME),
        contents: b"pico-8 cartridge\n".to_vec(),
    });

    assert_eq!(app.project().picotron_target(), None);
    assert!(app.take_file_requests().is_empty());
    assert!(status_line(&app).contains("CANNOT USE MUSIC.P64: NOT A PICOTRON CART"));
}

fn golden_project() -> Project {
    let mut project = project_playing(
        &[
            (0, &[note(12, 2, 5), note(19, 3, 7)]),
            (1, &[note(24, 0, 3)]),
        ],
        &[[None, Some(0), Some(1), None], [Some(0), None, None, None]],
    );
    for id in [0, 1] {
        let phrase = project.phrase_mut(PhraseId::new(id));
        phrase.set_length(8);
        phrase.set_speed(12);
    }
    project
}

fn row(pitch: u8, instrument: u8, volume: u8) -> PicotronRow {
    PicotronRow {
        pitch,
        instrument,
        volume,
        effect: 0,
        parameter: 0,
    }
}

#[test]
fn every_track_holds_64_rows_and_ends_where_its_loop_start_says_when_its_loop_end_is_0() {
    let image = music_image(&exported(golden_project()), MUSIC_FILE);

    let track = image.track(0);
    assert_eq!(track.row_count, 64);
    assert_eq!((track.loop_start, track.loop_end), (8, 0));
}

#[test]
fn each_compiled_sfx_becomes_one_track_with_pitch_up_24_and_volume_times_8() {
    let image = music_image(&exported(golden_project()), MUSIC_FILE);

    let first = image.track(0);
    assert_eq!((first.played_length(), first.speed), (8, 12));
    assert_eq!(first.rows[..2], [row(36, 2, 40), row(43, 3, 56)]);
    let second = image.track(1);
    assert_eq!((second.played_length(), second.speed), (8, 12));
    assert_eq!(second.rows[0], row(48, 0, 24));
}

#[test]
fn each_pattern_plays_its_tracks_on_channels_0_to_3_with_4_to_7_off() {
    let image = music_image(&exported(golden_project()), MUSIC_FILE);

    let first = image.pattern(0);
    assert_eq!(first.channel_mask, 0b0110);
    assert_eq!(first.tracks[1..3], [0, 1]);
    let second = image.pattern(1);
    assert_eq!(second.channel_mask, 0b0001);
    assert_eq!(second.tracks[0], 0);
    assert_eq!(image.pattern(2).channel_mask, 0);
}

#[test]
fn picotron_export_reports_on_the_status_line_and_leaves_undo_alone() {
    let mut app = with_target(golden_project(), CART_NAME);
    app.apply(Action::HexDigit(7));
    let edited = app.project().song_cell(0, 0);

    picotron_export(&mut app, &new_picotron_cart());

    assert!(status_line(&app).starts_with("EXPORTED TO MUSIC.P64: 1 FILE."));
    app.apply(Action::Undo);
    assert_ne!(app.project().song_cell(0, 0), edited);
    app.apply(Action::Undo);
    assert!(status_line(&app).contains("NOTHING TO UNDO"));
}

#[test]
fn a_refused_picotron_export_writes_nothing_and_lists_cart_exports_failures() {
    let mut app = with_target(Project::new(), CART_NAME);

    let requests = picotron_export_requests(&mut app, &new_picotron_cart());

    assert!(requests.is_empty());
    assert!(status_line(&app).contains("EXPORT FAILED: 1 PROBLEM"));
    assert_eq!(right_slot(&app, 0), "LOG");
}

fn listed(app: &mut App, directory: PathBuf, folders: &[&str]) {
    assert_eq!(
        app.take_file_requests(),
        [FileRequest::List {
            directory: directory.clone()
        }]
    );
    app.receive_file(FileResponse::Listed {
        directory,
        entries: folders
            .iter()
            .map(|name| DirectoryEntry {
                name: (*name).to_owned(),
                is_directory: true,
            })
            .collect(),
    });
}

fn opened(project: &Project) -> App {
    let mut app = App::new();
    app.apply(Action::OpenProject);
    app.take_file_requests();
    app.receive_file(FileResponse::Listed {
        directory: PathBuf::from("."),
        entries: vec![DirectoryEntry {
            name: "song.ptrk".to_owned(),
            is_directory: false,
        }],
    });
    app.apply(Action::Move(Direction::Down));
    app.apply(Action::Confirm);
    app.take_file_requests();
    app.receive_file(FileResponse::Read {
        path: in_folder("song.ptrk"),
        contents: project_file::write(project),
    });
    app
}

#[test]
fn the_picotron_target_path_is_relative_to_the_project_file() {
    let mut project = one_note_project();
    project.set_picotron_target(Some(PicotronTarget {
        path: "carts/music.p64".to_owned(),
        owned_files: Vec::new(),
    }));
    let mut app = opened(&project);

    app.apply(Action::PicotronExport);

    assert_eq!(
        app.take_file_requests(),
        [FileRequest::ReadBytes {
            path: Path::new(".").join("carts").join(CART_NAME)
        }]
    );
}

#[test]
fn a_new_picotron_cart_is_named_after_the_project_and_linked_beside_it() {
    let mut app = opened(&one_note_project());
    app.apply(Action::PicotronExport);
    answer_listing(&mut app, &[]);

    assert_eq!(right_slot(&app, 2), ">NAME song.p64_");
    app.apply(Action::Confirm);
    let (path, _) = one_write(&mut app);
    app.receive_file(FileResponse::Written { path });

    assert_eq!(app.project().picotron_target().unwrap().path, "song.p64");
    assert!(app.has_unsaved_changes());
}

#[test]
fn saving_into_another_folder_keeps_the_picotron_target_pointing_at_the_same_cart() {
    let mut app = with_target(one_note_project(), CART_NAME);

    app.apply(Action::SaveAs);
    listed(&mut app, PathBuf::from("."), &["songs"]);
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
    assert_eq!(saved.picotron_target().unwrap().path, "../music.p64");
    assert!(!app.has_unsaved_changes());
}
