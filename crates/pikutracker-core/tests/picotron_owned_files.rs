mod picotron_support;
mod support;

use picotron_support::{
    CART_NAME, answer_listing, in_folder, mark, new_picotron_cart, note, one_write,
    picotron_export, picotron_export_requests, project_playing, type_name, with_target,
};
use pikutracker_core::app::{Action, App, Direction, FileRequest, FileResponse, layout};
use pikutracker_core::picotron_cart::{PicotronCart, Section};
use pikutracker_core::project::{Project, SongRowMarks};
use pikutracker_core::project_file;
use support::{pane_text, status_line};

const STOP: SongRowMarks = SongRowMarks {
    loop_start: false,
    loop_back: false,
    stop: true,
};
const NO_MARKS: SongRowMarks = SongRowMarks {
    loop_start: false,
    loop_back: false,
    stop: false,
};

fn two_tunes() -> Project {
    let mut project = project_playing(
        &[(0, &[note(12, 0, 5)]), (1, &[note(13, 0, 5)])],
        &[[Some(0), None, None, None], [Some(1), None, None, None]],
    );
    mark(&mut project, 0, STOP);
    project
}

fn owned_names(app: &App) -> Vec<String> {
    app.project()
        .picotron_target()
        .unwrap()
        .owned_files
        .iter()
        .map(|file| file.path.clone())
        .collect()
}

fn sections(cart: &[u8]) -> Vec<String> {
    PicotronCart::read(cart)
        .unwrap()
        .sections()
        .iter()
        .map(|section| section.path().to_owned())
        .collect()
}

fn with(cart: &[u8], path: &str, file: &[u8]) -> Vec<u8> {
    let mut cart = PicotronCart::read(cart).unwrap();
    cart.set_section(Section::binary(path, file));
    cart.write()
}

fn without(cart: &[u8], path: &str) -> Vec<u8> {
    let mut cart = PicotronCart::read(cart).unwrap();
    cart.remove_section(path);
    cart.write()
}

fn exported_two_tunes() -> (App, Vec<u8>) {
    let mut app = with_target(two_tunes(), CART_NAME);
    let cart = picotron_export(&mut app, &new_picotron_cart());
    (app, cart)
}

fn merge_the_tunes(app: &mut App) {
    let mut project = app.project().clone();
    mark(&mut project, 0, NO_MARKS);
    *app = App::with_project(project);
}

fn status(app: &App) -> String {
    status_line(app).trim_end().to_owned()
}

#[test]
fn after_picotron_export_the_target_lists_each_written_file_with_a_hash() {
    let (app, _) = exported_two_tunes();

    assert_eq!(owned_names(&app), ["sfx/1.sfx", "sfx/2.sfx"]);
    let target = app.project().picotron_target().unwrap();
    assert_ne!(target.owned_files[0].hash, target.owned_files[1].hash);
}

#[test]
fn exporting_again_leaves_main_lua_as_it_is_and_unowned() {
    let (mut app, cart) = exported_two_tunes();
    let empty_main = ":: main.lua\n--[[pod_format=\"raw\"]]\n\n";
    let edited_main = ":: main.lua\n--[[pod_format=\"raw\"]]\nprint(\"hi\")\n";
    let text = String::from_utf8(cart).unwrap();
    assert!(text.contains(empty_main));
    let edited = text.replace(empty_main, edited_main).into_bytes();

    let again = picotron_export(&mut app, &edited);

    assert_eq!(again, edited);
    assert_eq!(owned_names(&app), ["sfx/1.sfx", "sfx/2.sfx"]);
}

#[test]
fn exporting_into_a_picotron_cart_without_main_lua_does_not_add_one() {
    let mut app = with_target(two_tunes(), CART_NAME);
    let older = without(&new_picotron_cart(), "main.lua");

    let written = picotron_export(&mut app, &older);

    assert_eq!(
        sections(&written),
        ["gfx/", "map/", "sfx/", "sfx/1.sfx", "sfx/2.sfx"]
    );
}

#[test]
fn the_owned_files_survive_a_save_and_reload() {
    let (app, _) = exported_two_tunes();

    let reloaded = project_file::parse(&project_file::write(app.project())).unwrap();

    assert_eq!(reloaded.picotron_target(), app.project().picotron_target());
}

#[test]
fn exporting_again_into_the_files_it_wrote_asks_nothing() {
    let (mut app, cart) = exported_two_tunes();

    let again = picotron_export(&mut app, &cart);

    assert_eq!(again, cart);
}

#[test]
fn an_owned_file_edited_in_picotron_asks_before_it_is_overwritten() {
    let (mut app, cart) = exported_two_tunes();
    let edited = with(&cart, "sfx/2.sfx", b"edited in picotron");

    let requests = picotron_export_requests(&mut app, &edited);

    assert_eq!(requests, []);
    assert_eq!(
        status(&app),
        "SFX/2.SFX CHANGED IN MUSIC.P64  ENTER OVERWRITE  ESC CANCEL"
    );
}

#[test]
fn enter_overwrites_the_edited_file() {
    let (mut app, cart) = exported_two_tunes();
    let edited = with(&cart, "sfx/2.sfx", b"edited in picotron");
    picotron_export_requests(&mut app, &edited);

    app.apply(Action::Confirm);

    let (_, written) = one_write(&mut app);
    assert_eq!(written, cart);
}

#[test]
fn esc_leaves_the_edited_file_and_the_owned_list_alone() {
    let (mut app, cart) = exported_two_tunes();
    let owned = app.project().picotron_target().cloned();
    let edited = with(&cart, "sfx/2.sfx", b"edited in picotron");
    picotron_export_requests(&mut app, &edited);

    app.apply(Action::Cancel);

    assert_eq!(app.take_file_requests(), []);
    assert_eq!(app.project().picotron_target().cloned(), owned);
}

fn log_items(app: &App) -> Vec<String> {
    let mut items: Vec<String> = Vec::new();
    for row in 1..layout::RIGHT_SLOT.rows {
        let line = pane_text(app, layout::RIGHT_SLOT, row);
        let line = line.trim();
        if let Some(text) = line.strip_prefix("ERR ") {
            items.push(text.trim().to_owned());
        } else if let Some(item) = items.last_mut().filter(|_| !line.is_empty()) {
            item.push(' ');
            item.push_str(line);
        }
    }
    items
}

fn refused_by_their_file(path: &str) -> (App, Vec<FileRequest>) {
    let mut app = with_target(two_tunes(), CART_NAME);
    let theirs = with(&new_picotron_cart(), path, b"another project's tune");
    let requests = picotron_export_requests(&mut app, &theirs);
    (app, requests)
}

#[test]
fn a_file_the_project_does_not_own_refuses_the_export_and_writes_nothing() {
    let (app, requests) = refused_by_their_file("sfx/2.sfx");

    assert_eq!(requests, []);
    assert!(
        status(&app).contains("EXPORT FAILED: 1 PROBLEM"),
        "{}",
        status(&app)
    );
    assert_eq!(
        log_items(&app),
        ["SFX/2.SFX IS NOT THIS PROJECT'S: NAME TUNE 2 TO WRITE ANOTHER FILE ENTER GO TO SONG"]
    );
    assert_eq!(app.project().picotron_target().unwrap().owned_files, []);
}

#[test]
fn enter_on_a_file_the_project_does_not_own_goes_to_its_tune() {
    let (mut app, _) = refused_by_their_file("sfx/2.sfx");
    app.apply(Action::FocusNext);

    app.apply(Action::Confirm);

    let song: Vec<String> = (0..4)
        .map(|row| pane_text(&app, layout::SONG, row))
        .collect();
    assert!(
        song.iter().any(|line| line.starts_with("01 [01]")),
        "{song:?}"
    );
}

#[test]
fn a_file_the_project_does_not_own_holding_what_the_export_writes_is_taken_over() {
    let mut app = with_target(two_tunes(), CART_NAME);
    let (_, cart) = exported_two_tunes();
    let theirs = without(&cart, "sfx/2.sfx");

    let written = picotron_export(&mut app, &theirs);

    assert_eq!(written, cart);
    assert_eq!(owned_names(&app), ["sfx/1.sfx", "sfx/2.sfx"]);
}

#[test]
fn an_unedited_file_that_no_longer_matches_a_tune_is_deleted() {
    let (mut app, cart) = exported_two_tunes();
    merge_the_tunes(&mut app);

    let written = picotron_export(&mut app, &cart);

    assert_eq!(
        sections(&written),
        ["gfx/", "map/", "sfx/", "main.lua", "sfx/1.sfx"]
    );
    assert_eq!(owned_names(&app), ["sfx/1.sfx"]);
}

#[test]
fn an_owned_file_already_gone_from_the_cart_is_let_go() {
    let (mut app, cart) = exported_two_tunes();
    merge_the_tunes(&mut app);

    picotron_export(&mut app, &without(&cart, "sfx/2.sfx"));

    assert_eq!(owned_names(&app), ["sfx/1.sfx"]);
}

#[test]
fn an_edited_file_that_no_longer_matches_a_tune_asks_before_it_is_deleted() {
    let (mut app, cart) = exported_two_tunes();
    merge_the_tunes(&mut app);
    let edited = with(&cart, "sfx/2.sfx", b"edited in picotron");

    let requests = picotron_export_requests(&mut app, &edited);

    assert_eq!(requests, []);
    assert_eq!(
        status(&app),
        "SFX/2.SFX CHANGED IN MUSIC.P64, NO LONGER A TUNE  ENTER DELETE  ESC KEEP"
    );
}

#[test]
fn enter_deletes_the_edited_leftover() {
    let (mut app, cart) = exported_two_tunes();
    merge_the_tunes(&mut app);
    picotron_export_requests(&mut app, &with(&cart, "sfx/2.sfx", b"edited"));

    app.apply(Action::Confirm);

    let (path, written) = one_write(&mut app);
    app.receive_file(FileResponse::Written { path });
    assert_eq!(
        sections(&written),
        ["gfx/", "map/", "sfx/", "main.lua", "sfx/1.sfx"]
    );
    assert_eq!(owned_names(&app), ["sfx/1.sfx"]);
}

#[test]
fn esc_keeps_the_edited_leftover_and_lets_it_go() {
    let (mut app, cart) = exported_two_tunes();
    merge_the_tunes(&mut app);
    let edited = with(&cart, "sfx/2.sfx", b"edited");
    picotron_export_requests(&mut app, &edited);

    app.apply(Action::Cancel);
    assert_eq!(
        app.take_file_requests(),
        [FileRequest::ReadBytes {
            path: in_folder(CART_NAME)
        }]
    );
    app.receive_file(FileResponse::BytesRead {
        path: in_folder(CART_NAME),
        contents: edited.clone(),
    });

    let (path, written) = one_write(&mut app);
    app.receive_file(FileResponse::Written { path });
    let written = PicotronCart::read(&written).unwrap();
    let kept = PicotronCart::read(&edited).unwrap();
    assert_eq!(written.section("sfx/2.sfx"), kept.section("sfx/2.sfx"));
    assert_eq!(owned_names(&app), ["sfx/1.sfx"]);
}

#[test]
fn a_leftover_is_asked_about_before_an_overwrite() {
    let (mut app, cart) = exported_two_tunes();
    merge_the_tunes(&mut app);
    let edited = with(&with(&cart, "sfx/2.sfx", b"two"), "sfx/1.sfx", b"one");
    picotron_export_requests(&mut app, &edited);
    assert!(status(&app).starts_with("SFX/2.SFX CHANGED IN MUSIC.P64, NO LONGER A TUNE"));

    app.apply(Action::Confirm);

    assert_eq!(app.take_file_requests(), []);
    assert_eq!(
        status(&app),
        "SFX/1.SFX CHANGED IN MUSIC.P64  ENTER OVERWRITE  ESC CANCEL"
    );
}

#[test]
fn a_moved_picotron_cart_asks_to_be_located() {
    let (mut app, _) = exported_two_tunes();

    app.apply(Action::PicotronExport);
    app.take_file_requests();
    app.receive_file(FileResponse::Missing {
        path: in_folder(CART_NAME),
    });

    assert_eq!(
        status(&app),
        "MUSIC.P64 NOT FOUND  ENTER LOCATE  ESC CANCEL"
    );
}

#[test]
fn locating_a_moved_picotron_cart_keeps_the_owned_files_and_exports_to_it() {
    let (mut app, cart) = exported_two_tunes();
    let owned = app.project().picotron_target().unwrap().owned_files.clone();
    app.apply(Action::PicotronExport);
    app.take_file_requests();
    app.receive_file(FileResponse::Missing {
        path: in_folder(CART_NAME),
    });

    app.apply(Action::Confirm);
    answer_listing(&mut app, &["moved.p64", "moved.p64.png", "notes.txt"]);
    app.apply(Action::Move(Direction::Down));
    app.apply(Action::Confirm);

    let moved = in_folder("moved.p64");
    assert_eq!(
        app.take_file_requests(),
        [FileRequest::ReadBytes {
            path: moved.clone()
        }]
    );
    let target = app.project().picotron_target().unwrap();
    assert_eq!(target.path, "moved.p64");
    assert_eq!(target.owned_files, owned);
    app.receive_file(FileResponse::BytesRead {
        path: moved,
        contents: cart.clone(),
    });
    let (_, written) = one_write(&mut app);
    assert_eq!(written, cart);
}

#[test]
fn esc_does_not_locate_a_moved_picotron_cart() {
    let (mut app, _) = exported_two_tunes();
    app.apply(Action::PicotronExport);
    app.take_file_requests();
    app.receive_file(FileResponse::Missing {
        path: in_folder(CART_NAME),
    });

    app.apply(Action::Cancel);

    assert_eq!(app.take_file_requests(), []);
    assert_eq!(app.project().picotron_target().unwrap().path, CART_NAME);
}

#[test]
fn png_and_rom_picotron_carts_are_refused_with_a_message() {
    for name in ["music.p64.png", "music.p64.rom", "MUSIC.P64.PNG"] {
        let mut app = App::with_project(two_tunes());
        app.apply(Action::PicotronExport);
        answer_listing(&mut app, &[]);
        type_name(&mut app, name);

        app.apply(Action::Confirm);

        assert_eq!(app.take_file_requests(), [], "{name}");
        assert!(
            status_line(&app)
                .contains("A PICOTRON CART MUST BE A .P64 FILE, NOT .P64.PNG OR .P64.ROM"),
            "{name}: {}",
            status_line(&app)
        );
        assert_eq!(app.project().picotron_target(), None, "{name}");
    }
}

#[test]
fn undo_leaves_the_owned_files_as_the_last_export_wrote_them() {
    let mut app = with_target(two_tunes(), CART_NAME);
    app.apply(Action::HexDigit(7));
    picotron_export(&mut app, &new_picotron_cart());
    let owned = app.project().picotron_target().cloned();

    app.apply(Action::Undo);

    assert_eq!(app.project().picotron_target().cloned(), owned);
    assert!(app.has_unsaved_changes());
}
