mod nekomata_support;
mod picotron_support;
mod support;

use nekomata_support::{Disk, in_folder, move_to, opened, right_slot_lines};
use pikutracker_core::app::{Action, App, Direction, FileRequest, layout};
use pikutracker_core::keymap::{Key, KeyPress, Modifiers};
use pikutracker_core::project::{C64Target, Claim, PicotronTarget, Project, TargetCart};
use pikutracker_core::screen::palette::Colour;
use std::time::Duration;
use support::{M8_STYLE, PC_TRACKER, launched, one_phrase_in_the_song, status_line};

fn press(app: &mut App, key: Key, modifiers: Modifiers) {
    if let Some(action) = app.key_down(KeyPress::new(key, modifiers), Duration::ZERO) {
        app.apply(action);
    }
    if let Some(action) = app.key_up(key) {
        app.apply(action);
    }
}

fn press_ctrl_e(app: &mut App) {
    press(app, Key::Char('e'), Modifiers::CTRL);
}

#[test]
fn ctrl_e_opens_the_export_menu_listing_every_export_in_both_presets() {
    for config in [PC_TRACKER, M8_STYLE] {
        let mut app = launched(App::new(), config);

        press_ctrl_e(&mut app);

        let lines = right_slot_lines(&app);
        assert_eq!(
            lines[..7],
            [
                "EXPORT MENU",
                ">PICO-8 EXPORT",
                " PICOTRON EXPORT",
                " C64 EXPORT",
                " AUDIO EXPORT",
                " NEKOMATA EXPORT",
                " NEKOMATA EXPORT TO",
            ],
            "{config}"
        );
        assert!(lines[7..].iter().all(String::is_empty), "{lines:#?}");
        assert_eq!(status_line(&app), "UP/DOWN PICK  ENTER CHOOSE  ESC CANCEL");
    }
}

fn with_every_target() -> Project {
    let mut project = one_phrase_in_the_song();
    project.set_target_cart(Some(TargetCart {
        path: "carts/game.p8".to_owned(),
        claim: Claim::default(),
        claimed_bytes_hash: None,
    }));
    project.set_picotron_target(Some(PicotronTarget {
        path: "tunes.p64".to_owned(),
        owned_files: Vec::new(),
    }));
    project.set_c64_target(Some(C64Target {
        path: "music.sng".to_owned(),
        hash: None,
    }));
    project
}

fn menu_title(app: &App) -> String {
    right_slot_lines(app)[0].clone()
}

fn choose(app: &mut App, export: &str) {
    app.apply(Action::ExportMenu);
    move_to(app, export);
    app.apply(Action::Confirm);
}

#[test]
fn escape_and_the_menus_own_key_close_it_without_exporting() {
    for config in [
        PC_TRACKER,
        r#"(version: 1, keys: {"ExportMenu": "Ctrl+K"})"#,
    ] {
        let mut app = launched(App::with_project(with_every_target()), config);
        let before = right_slot_lines(&app);
        let own_key = if config == PC_TRACKER { 'e' } else { 'k' };
        for (key, modifiers) in [
            (Key::Escape, Modifiers::NONE),
            (Key::Char(own_key), Modifiers::CTRL),
        ] {
            press(&mut app, Key::Char(own_key), Modifiers::CTRL);
            assert_eq!(menu_title(&app), "EXPORT MENU", "{config}");

            press(&mut app, key, modifiers);

            assert_eq!(right_slot_lines(&app), before, "{config} {key:?}");
            assert_eq!(app.take_file_requests(), []);
        }
    }
}

#[test]
fn choosing_an_export_closes_the_menu_and_reads_the_target_of_that_export() {
    for (export, target) in [
        ("PICO-8 EXPORT", "carts/game.p8"),
        ("PICOTRON EXPORT", "tunes.p64"),
        ("C64 EXPORT", "music.sng"),
    ] {
        let mut app = App::with_project(with_every_target());

        choose(&mut app, export);

        assert_ne!(menu_title(&app), "EXPORT MENU", "{export}");
        assert_eq!(
            app.take_file_requests(),
            [FileRequest::ReadBytes {
                path: in_folder(target),
            }],
            "{export}"
        );
    }
}

#[test]
fn an_export_chosen_without_a_target_asks_for_one_and_escape_returns_to_the_panes() {
    for (export, asks) in [
        ("PICO-8 EXPORT", "CART"),
        ("PICOTRON EXPORT", "PICOTRON TARGET"),
        ("C64 EXPORT", "C64 TARGET"),
        ("AUDIO EXPORT", "AUDIO EXPORT"),
        ("NEKOMATA EXPORT", "NEKOMATA FOLDER"),
        ("NEKOMATA EXPORT TO", "NEKOMATA FOLDER"),
    ] {
        let mut app = opened(
            &one_phrase_in_the_song(),
            "song.ptrk",
            &mut Disk::nekomata_project(),
        );
        let panes = right_slot_lines(&app);

        choose(&mut app, export);
        assert_eq!(menu_title(&app), asks, "{export}");
        app.apply(Action::Cancel);

        assert_eq!(right_slot_lines(&app), panes, "{export}");
    }
}

#[test]
fn other_keys_do_nothing_while_the_menu_is_open() {
    let mut app = App::with_project(with_every_target());
    app.apply(Action::ExportMenu);
    let menu = app.grid().text_dump();

    for action in [
        Action::Save,
        Action::Clear,
        Action::HexDigit(7),
        Action::ToggleLog,
        Action::Move(Direction::Up),
    ] {
        app.apply(action);

        assert_eq!(app.grid().text_dump(), menu, "{action:?}");
        assert_eq!(app.take_file_requests(), [], "{action:?}");
    }
    assert_eq!(*app.project(), with_every_target());
}

const BOUND: &str = r#"(version: 1, keys: {"C64Export": "Ctrl+Alt+E", "AudioExport": "Ctrl+Alt+A", "NekomataExportTo": "F12"})"#;

#[test]
fn a_row_names_the_key_its_export_is_bound_to_in_config_ron() {
    let mut app = launched(App::new(), BOUND);

    app.apply(Action::ExportMenu);

    assert_eq!(
        right_slot_lines(&app)[1..7],
        [
            ">PICO-8 EXPORT",
            " PICOTRON EXPORT",
            " C64 EXPORT          ^ALT+E",
            " AUDIO EXPORT        ^ALT+A",
            " NEKOMATA EXPORT",
            " NEKOMATA EXPORT TO  F12",
        ]
    );
}

#[test]
fn an_exports_own_key_runs_it_from_the_panes_and_from_the_menu() {
    for menu_open in [false, true] {
        let mut app = launched(App::with_project(with_every_target()), BOUND);
        if menu_open {
            press_ctrl_e(&mut app);
        }

        press(&mut app, Key::Char('e'), Modifiers::CTRL_ALT);

        assert_ne!(menu_title(&app), "EXPORT MENU", "{menu_open}");
        assert_eq!(
            app.take_file_requests(),
            [FileRequest::ReadBytes {
                path: in_folder("music.sng"),
            }],
            "{menu_open}"
        );
        press_ctrl_e(&mut app);
        let picked = if menu_open { 3 } else { 1 };
        assert!(
            right_slot_lines(&app)[picked].starts_with('>'),
            "{menu_open}"
        );
    }
}

#[test]
fn a_row_shows_the_name_of_its_target_dimmed() {
    let mut app = App::with_project(with_every_target());

    app.apply(Action::ExportMenu);

    assert_eq!(
        right_slot_lines(&app)[1..7],
        [
            ">PICO-8 EXPORT       game.p8",
            " PICOTRON EXPORT     tunes.p64",
            " C64 EXPORT          music.sng",
            " AUDIO EXPORT",
            " NEKOMATA EXPORT",
            " NEKOMATA EXPORT TO",
        ]
    );
    let target_column = layout::RIGHT_SLOT.column + " PICO-8 EXPORT       ".len();
    assert_eq!(app.grid().cell(target_column, 1).style.fg, Colour::DarkGrey);
}

#[test]
fn a_target_stands_after_the_longest_key_and_a_long_name_keeps_its_end() {
    let mut project = with_every_target();
    let name = format!("{}.sng", "x".repeat(60));
    project.set_c64_target(Some(C64Target {
        path: name.clone(),
        hash: None,
    }));
    let mut app = launched(App::with_project(project), BOUND);

    app.apply(Action::ExportMenu);

    let lines = right_slot_lines(&app);
    assert_eq!(lines[1], ">PICO-8 EXPORT               game.p8");
    let c64 = " C64 EXPORT          ^ALT+E  ";
    let shown = &name[name.len() - (layout::RIGHT_SLOT.width - c64.len())..];
    assert_eq!(lines[3], format!("{c64}{shown}"));
}

#[test]
fn the_menu_reopens_on_the_last_export_chosen_even_one_that_was_cancelled() {
    let mut app = App::new();
    choose(&mut app, "C64 EXPORT");
    app.apply(Action::Cancel);

    app.apply(Action::ExportMenu);
    assert!(right_slot_lines(&app)[3].starts_with(">C64 EXPORT"));
    app.apply(Action::Move(Direction::Down));
    app.apply(Action::Cancel);

    app.apply(Action::ExportMenu);
    assert!(right_slot_lines(&app)[3].starts_with(">C64 EXPORT"));
}

#[test]
fn the_arrows_move_the_menus_cursor_while_cells_are_selected_in_both_presets() {
    for config in [PC_TRACKER, M8_STYLE] {
        let mut app = launched(App::with_project(one_phrase_in_the_song()), config);
        app.apply(Action::Select(Direction::Down));
        press_ctrl_e(&mut app);

        press(&mut app, Key::Down, Modifiers::NONE);

        let lines = right_slot_lines(&app);
        assert!(lines[2].starts_with('>'), "{config} {lines:#?}");
    }
}

#[test]
fn opening_and_closing_the_menu_is_not_an_edit() {
    let mut app = App::with_project(one_phrase_in_the_song());
    app.apply(Action::ExportMenu);
    app.apply(Action::Move(Direction::Down));
    app.apply(Action::ExportMenu);

    assert!(!app.has_unsaved_changes());
    app.apply(Action::Undo);
    assert_eq!(status_line(&app), "NOTHING TO UNDO");
}

#[test]
fn the_arrows_move_the_file_lists_cursor_while_cells_are_selected_in_both_presets() {
    for config in [PC_TRACKER, M8_STYLE] {
        let mut app = launched(App::with_project(one_phrase_in_the_song()), config);
        app.apply(Action::Select(Direction::Down));
        choose(&mut app, "C64 EXPORT");
        let before = right_slot_lines(&app);

        press(&mut app, Key::Down, Modifiers::NONE);

        assert_eq!(before[0], "C64 TARGET");
        assert_ne!(right_slot_lines(&app), before, "{config}");
    }
}

#[test]
fn the_chords_the_exports_had_do_nothing_in_both_presets() {
    for config in [PC_TRACKER, M8_STYLE] {
        let mut app = launched(App::with_project(with_every_target()), config);
        let before = app.grid().text_dump();

        press(&mut app, Key::Char('e'), Modifiers::CTRL_SHIFT);
        press(&mut app, Key::Char('e'), Modifiers::CTRL_ALT);

        assert_eq!(app.grid().text_dump(), before, "{config}");
        assert_eq!(app.take_file_requests(), [], "{config}");
    }
}

#[test]
fn quit_asks_over_the_menu_and_escape_returns_to_it() {
    let mut app = App::with_project(one_phrase_in_the_song());
    app.apply(Action::HexDigit(1));
    app.apply(Action::ExportMenu);
    let menu = app.grid().text_dump();

    app.apply(Action::Quit);
    assert_ne!(app.grid().text_dump(), menu);
    app.apply(Action::Cancel);

    assert_eq!(app.grid().text_dump(), menu);
}
