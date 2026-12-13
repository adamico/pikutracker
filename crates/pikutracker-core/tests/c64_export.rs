mod c64_support;
mod picotron_support;
mod support;

use c64_support::{
    SONG_NAME, c64_export, c64_export_over, c64_export_requests, exported_song, log_items,
    read_song, with_c64_target,
};
use picotron_support::{answer_listing, in_folder, note, one_write, project_playing, type_name};
use pikutracker_core::app::{
    Action, App, Direction, DirectoryEntry, FileRequest, FileResponse, KeyContext, layout,
};
use pikutracker_core::c64_export::c64_target_hash;
use pikutracker_core::keymap::{KeyHint, Keymap, Preset, Trigger};
use pikutracker_core::project::{ChainId, Project, Step};
use pikutracker_core::project_file;
use std::collections::BTreeMap;
use std::path::PathBuf;
use support::{pane_text, status_line};

fn key_names(keymap: &Keymap, action: Action) -> Vec<String> {
    keymap
        .triggers_for(action, KeyContext::Navigation)
        .iter()
        .map(Trigger::to_string)
        .collect()
}

#[test]
fn c64_export_has_a_key_in_both_presets_beside_the_other_exports() {
    for keymap in [Keymap::pc_tracker(), Keymap::m8_style()] {
        assert_eq!(key_names(&keymap, Action::C64Export), ["^ALT+E"]);
        assert_eq!(key_names(&keymap, Action::PicotronExport), ["^SHIFT+E"]);
        assert_eq!(key_names(&keymap, Action::Export), ["^E"]);
    }
}

#[test]
fn the_c64_export_hint_names_the_key_rebound_in_config_ron() {
    let keys = BTreeMap::from([("C64Export".to_owned(), "Ctrl+K".to_owned())]);
    let (keymap, problems) = Keymap::rebound(Preset::PcTracker, &keys);
    assert_eq!(problems, []);

    let hint = keymap.hint_line(
        KeyContext::Navigation,
        &[KeyHint::named(&Action::C64Export)],
    );

    assert_eq!(hint, "^K C64 EXPORT");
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

fn new_goattracker_song_write(app: &mut App, name: &str) -> (PathBuf, Vec<u8>) {
    app.apply(Action::C64Export);
    answer_listing(app, &[]);
    type_name(app, name);
    app.apply(Action::Confirm);
    one_write(app)
}

fn pick_the_listed_goattracker_song(app: &mut App, contents: &[u8]) {
    app.apply(Action::C64Export);
    answer_listing(app, &[SONG_NAME]);
    app.apply(Action::Move(Direction::Down));
    app.apply(Action::Move(Direction::Down));
    app.apply(Action::Confirm);
    assert_eq!(
        app.take_file_requests(),
        [FileRequest::ReadBytes {
            path: in_folder(SONG_NAME)
        }]
    );
    app.receive_file(FileResponse::BytesRead {
        path: in_folder(SONG_NAME),
        contents: contents.to_vec(),
    });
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
fn without_a_c64_target_c64_export_lists_the_goattracker_songs() {
    let mut app = without_a_target();

    app.apply(Action::C64Export);
    answer_listing(&mut app, &["b.sng", "game.p8", "music.p64", "a.SNG"]);

    assert_eq!(right_slot(&app, 0), "C64 TARGET");
    assert_eq!(right_slot(&app, 2), ">NAME _");
    assert_eq!(right_slot(&app, 3), " ../");
    assert_eq!(right_slot(&app, 4), " a.SNG");
    assert_eq!(right_slot(&app, 5), " b.sng");
    assert_eq!(right_slot(&app, 6), "");
}

#[test]
fn a_typed_name_writes_a_new_goattracker_song_before_it_becomes_the_c64_target() {
    let mut app = without_a_target();

    let (path, contents) = new_goattracker_song_write(&mut app, "tune");

    assert_eq!(path, in_folder("tune.sng"));
    assert_eq!(read_song(&contents).subtunes.len(), 1);
    assert_eq!(app.project().c64_target(), None);

    app.receive_file(FileResponse::Written { path });

    assert_eq!(app.project().c64_target().unwrap().path, "tune.sng");
    assert!(app.take_file_requests().is_empty());
    assert!(status_line(&app).starts_with("EXPORTED TO TUNE.SNG."));
}

#[test]
fn a_failed_new_goattracker_song_leaves_no_c64_target() {
    let mut app = without_a_target();
    let (path, _) = new_goattracker_song_write(&mut app, "tune");

    app.receive_file(FileResponse::Failed {
        path,
        reason: "disk full".to_owned(),
    });

    assert_eq!(app.project().c64_target(), None);
    assert!(app.take_file_requests().is_empty());
    assert!(status_line(&app).contains("CANNOT CREATE TUNE.SNG: DISK FULL"));
}

#[test]
fn an_existing_goattracker_song_picked_in_the_list_asks_before_it_is_overwritten() {
    let mut app = without_a_target();

    pick_the_listed_goattracker_song(&mut app, b"GTS5 written elsewhere");

    assert_eq!(app.take_file_requests(), []);
    assert_eq!(
        status_line(&app).trim_end(),
        "MUSIC.SNG EXISTS  ENTER OVERWRITE  ESC CANCEL"
    );
    assert_eq!(app.project().c64_target(), None);
    assert!(!app.has_unsaved_changes());
}

#[test]
fn enter_overwrites_a_picked_goattracker_song_which_becomes_the_c64_target_once_written() {
    let mut app = without_a_target();
    pick_the_listed_goattracker_song(&mut app, b"GTS5 written elsewhere");

    app.apply(Action::Confirm);

    let (path, contents) = one_write(&mut app);
    assert_eq!(path, in_folder(SONG_NAME));
    assert_eq!(read_song(&contents).subtunes.len(), 1);
    assert_eq!(app.project().c64_target(), None);
    app.receive_file(FileResponse::Written { path });
    let target = app.project().c64_target().unwrap();
    assert_eq!(target.path, SONG_NAME);
    assert_eq!(target.hash, Some(c64_target_hash(&contents)));
}

#[test]
fn esc_leaves_a_picked_goattracker_song_unwritten_and_no_c64_target() {
    let mut app = without_a_target();
    pick_the_listed_goattracker_song(&mut app, b"GTS5 written elsewhere");

    app.apply(Action::Cancel);

    assert_eq!(app.take_file_requests(), []);
    assert_eq!(app.project().c64_target(), None);
    assert!(!app.has_unsaved_changes());
}

#[test]
fn a_picked_goattracker_song_whose_export_is_refused_leaves_the_project_unchanged() {
    let mut project = one_note_project();
    project
        .chain_mut(ChainId::new(0))
        .entry_mut(0)
        .as_mut()
        .unwrap()
        .set_transpose(60);
    let mut app = App::with_project(project);

    pick_the_listed_goattracker_song(&mut app, b"GTS5");

    assert_eq!(app.take_file_requests(), []);
    assert!(status_line(&app).contains("EXPORT FAILED: 1 PROBLEM"));
    assert_eq!(app.project().c64_target(), None);
    assert!(!app.has_unsaved_changes());
}

#[test]
fn the_name_of_an_existing_goattracker_song_picks_it_without_writing() {
    let mut app = without_a_target();
    app.apply(Action::C64Export);
    answer_listing(&mut app, &[SONG_NAME]);

    type_name(&mut app, "MUSIC");
    app.apply(Action::Confirm);

    assert_eq!(
        app.take_file_requests(),
        [FileRequest::ReadBytes {
            path: in_folder(SONG_NAME)
        }]
    );
}

#[test]
fn a_picked_file_that_is_not_a_goattracker_song_is_refused() {
    let mut app = without_a_target();

    pick_the_listed_goattracker_song(&mut app, b"pico-8 cartridge\n");

    assert_eq!(app.project().c64_target(), None);
    assert!(app.take_file_requests().is_empty());
    assert!(status_line(&app).contains("CANNOT USE MUSIC.SNG: NOT A GOATTRACKER SONG"));
}

#[test]
fn a_new_goattracker_song_is_named_after_the_project_and_linked_beside_it() {
    let mut app = opened(&one_note_project());
    app.apply(Action::C64Export);
    answer_listing(&mut app, &[]);

    assert_eq!(right_slot(&app, 2), ">NAME song.sng_");
    app.apply(Action::Confirm);
    let (path, contents) = one_write(&mut app);
    app.receive_file(FileResponse::Written { path });

    assert_eq!(read_song(&contents).name, "song");
    assert_eq!(app.project().c64_target().unwrap().path, "song.sng");
    assert!(app.has_unsaved_changes());
}

#[test]
fn a_project_never_saved_writes_untitled_as_the_goattracker_song_name() {
    assert_eq!(exported_song(one_note_project()).name, "Untitled");
}

#[test]
fn a_goattracker_song_made_in_a_folder_is_linked_relative_to_the_project_file_and_exported_into_again()
 {
    let mut app = opened(&one_note_project());
    app.apply(Action::C64Export);
    listed(&mut app, PathBuf::from("."), &[("songs", true)]);
    app.apply(Action::Move(Direction::Down));
    app.apply(Action::Move(Direction::Down));
    app.apply(Action::Confirm);
    listed(&mut app, in_folder("songs"), &[]);
    app.apply(Action::Confirm);
    let (path, made) = one_write(&mut app);
    app.receive_file(FileResponse::Written { path });
    assert_eq!(app.project().c64_target().unwrap().path, "songs/song.sng");

    let requests = c64_export_over(&mut app, &made);

    let [FileRequest::WriteBytes { path, .. }] = &requests[..] else {
        panic!("expected one write, got {requests:?}");
    };
    assert_eq!(*path, in_folder("songs").join("song.sng"));
}

#[test]
fn c64_export_reports_on_the_status_line_and_leaves_undo_alone() {
    let two_rows = project_playing(
        &[(0, &[note(12, 2, 5)])],
        &[[Some(0), None, None, None], [Some(0), None, None, None]],
    );
    let mut app = with_c64_target(two_rows, SONG_NAME);
    app.apply(Action::HexDigit(7));
    let edited = app.project().song_cell(0, 0);

    c64_export(&mut app);

    assert!(status_line(&app).starts_with("EXPORTED TO MUSIC.SNG."));
    app.apply(Action::Undo);
    assert_ne!(app.project().song_cell(0, 0), edited);
    app.apply(Action::Undo);
    assert!(status_line(&app).contains("NOTHING TO UNDO"));
}

#[test]
fn a_refused_c64_export_writes_nothing_and_lists_cart_exports_failures() {
    let mut project = one_note_project();
    project
        .chain_mut(ChainId::new(0))
        .entry_mut(0)
        .as_mut()
        .unwrap()
        .set_transpose(60);
    let mut app = with_c64_target(project, SONG_NAME);

    let requests = c64_export_requests(&mut app);

    assert!(requests.is_empty());
    assert!(status_line(&app).contains("EXPORT FAILED: 1 PROBLEM"));
    assert_eq!(right_slot(&app, 0), "LOG");
    assert_eq!(
        log_items(&app),
        ["PHRASE 00 STEP 00 ON T1 IS OUTSIDE C-0 TO D#5 ENTER GO TO NOTE"]
    );
}

#[test]
fn too_many_patterns_for_a_cart_are_refused_with_picotron_exports_wording() {
    let steps: Vec<[Step; 1]> = (0..65).map(|id| [note(id % 60, 0, 5)]).collect();
    let phrases: Vec<(u8, &[Step])> = (0..65)
        .map(|id| (id, &steps[usize::from(id)][..]))
        .collect();
    let song: Vec<[Option<u8>; 4]> = (0..65).map(|id| [Some(id), None, None, None]).collect();
    let mut app = with_c64_target(project_playing(&phrases, &song), SONG_NAME);

    let requests = c64_export_requests(&mut app);

    assert!(requests.is_empty());
    assert_eq!(
        log_items(&app),
        ["THE SONG NEEDS 65 PATTERNS, A CART HOLDS 64"]
    );
}

#[test]
fn a_typed_name_that_cart_export_refuses_writes_no_new_goattracker_song() {
    let mut app = App::with_project(Project::new());
    app.apply(Action::C64Export);
    answer_listing(&mut app, &[]);
    type_name(&mut app, "tune");

    app.apply(Action::Confirm);

    assert!(app.take_file_requests().is_empty());
    assert_eq!(app.project().c64_target(), None);
    assert!(status_line(&app).contains("EXPORT FAILED: 1 PROBLEM"));
}
