mod midi_support;
mod support;

use midi_support::{Song, TICKS_PER_STEP};
use pikutracker_core::app::layout::{self, Area};
use pikutracker_core::app::{
    Action, App, Direction, DirectoryEntry, FileResponse, LogItem, Report, Severity,
};
use pikutracker_core::keymap::{Key, KeyPress, Modifiers};
use pikutracker_core::player::{AudioRequest, PlayTarget};
use pikutracker_core::project::{ChainEntry, ChainId, PhraseId, Project};
use std::path::PathBuf;
use std::time::Duration;
use support::{M8_STYLE, apply, launched, let_the_notice_fade, pane_text, status_line};

const PC_TRACKER: &str = "(version: 1)";
const TO_THE_PHRASE_PANE: [Action; 2] = [Action::FocusPrevious, Action::FocusPrevious];
const MIDDLE_C: u8 = 0;
const NAME_COLUMNS: usize = 14;

fn one_phrase_in_the_song() -> Project {
    let mut project = Project::new();
    project.set_song_cell(0, 0, Some(ChainId::new(0)));
    *project.chain_mut(ChainId::new(0)).entry_mut(0) = Some(ChainEntry::new(PhraseId::new(0)));
    project
}

fn in_the_phrase_pane(config: &str) -> App {
    let mut app = launched(App::with_project(one_phrase_in_the_song()), config);
    apply(&mut app, &TO_THE_PHRASE_PANE);
    app
}

fn in_the_chain_pane(config: &str) -> App {
    let mut app = launched(App::with_project(one_phrase_in_the_song()), config);
    app.apply(Action::FocusPrevious);
    app
}

fn in_the_song_pane(config: &str) -> App {
    launched(App::with_project(one_phrase_in_the_song()), config)
}

fn in_the_multitrack(config: &str) -> App {
    let mut app = in_the_song_pane(config);
    app.apply(Action::FocusNext);
    app
}

fn in_the_cart_view(config: &str) -> App {
    let mut app = in_the_song_pane(config);
    app.apply(Action::ToggleCart);
    app
}

fn in_the_log(config: &str) -> App {
    let mut app = in_the_song_pane(config);
    app.apply(Action::ToggleLog);
    app
}

fn assert_lists_on_the_left(app: &App, expected: &[(&str, &str)]) {
    let lines = help_lines_over(app, layout::LEFT_AREA);
    for &(name, keys) in expected {
        assert_eq!(keys_of(&lines, name), Some(keys), "{name} in {lines:#?}");
    }
}

fn assert_lists(app: &App, expected: &[(&str, &str)]) {
    let lines = help_lines(app);
    for &(name, keys) in expected {
        let line = format!("{name} {keys}");
        assert!(lines.contains(&line), "{line} in {lines:#?}");
    }
}

fn help_names(app: &App) -> Vec<String> {
    help_names_over(app, layout::RIGHT_SLOT)
}

fn help_names_over(app: &App, area: Area) -> Vec<String> {
    help_entries(app, area)
        .into_iter()
        .map(|(name, _)| name)
        .collect()
}

fn right_slot(app: &App) -> Vec<String> {
    area_lines(app, layout::RIGHT_SLOT)
}

fn left_area(app: &App) -> Vec<String> {
    area_lines(app, layout::LEFT_AREA)
}

fn area_lines(app: &App, area: Area) -> Vec<String> {
    (0..area.rows)
        .map(|line| pane_text(app, area, line))
        .collect()
}

fn help_lines(app: &App) -> Vec<String> {
    help_lines_over(app, layout::RIGHT_SLOT)
}

fn help_lines_over(app: &App, area: Area) -> Vec<String> {
    help_entries(app, area)
        .into_iter()
        .map(|(name, keys)| {
            if keys.is_empty() {
                name
            } else {
                format!("{name} {keys}")
            }
        })
        .collect()
}

fn help_entries(app: &App, area: Area) -> Vec<(String, String)> {
    let slot = area_lines(app, area);
    assert_eq!(slot[0], "HELP", "{slot:#?}");
    let rows = &slot[1..];
    let mut entries: Vec<(String, String)> = Vec::new();
    for column in help_columns(rows, area.width) {
        for row in column.into_iter().filter(|row| !row.is_empty()) {
            let name_part: String = row.chars().take(NAME_COLUMNS).collect();
            if row.starts_with(' ') {
                let keys = row.trim();
                if let Some((_, previous)) = entries.last_mut().filter(|_| !keys.is_empty()) {
                    if !previous.is_empty() {
                        previous.push('/');
                    }
                    previous.push_str(keys);
                }
                continue;
            }
            let chars: Vec<char> = row.chars().collect();
            let (name, keys) = if chars.len() <= NAME_COLUMNS || chars[NAME_COLUMNS - 1] == ' ' {
                (
                    name_part.trim().to_owned(),
                    row.chars().skip(NAME_COLUMNS).collect::<String>(),
                )
            } else {
                let row = row.trim_end();
                let split = row.rfind(' ').unwrap_or(row.len());
                (row[..split].to_owned(), row[split..].to_owned())
            };
            entries.push((name, keys.trim().to_owned()));
        }
    }
    entries
}

fn help_columns(rows: &[String], width: usize) -> Vec<Vec<String>> {
    let column_width = width.div_ceil(2) - 1;
    let two_columns = column_width >= NAME_COLUMNS + 8
        && rows
            .iter()
            .all(|row| row.chars().nth(column_width).is_none_or(|ch| ch == ' '));
    if !two_columns {
        return vec![rows.to_vec()];
    }
    let part = |skip: usize, take: usize| -> Vec<String> {
        rows.iter()
            .map(|row| {
                let part: String = row.chars().skip(skip).take(take).collect();
                part.trim_end().to_owned()
            })
            .collect()
    };
    let left = part(0, column_width);
    let right = part(column_width + 1, width);
    vec![left, right]
}

fn keys_of<'a>(lines: &'a [String], name: &str) -> Option<&'a str> {
    lines.iter().find_map(|line| {
        line.strip_prefix(name)
            .and_then(|rest| rest.strip_prefix(' '))
            .filter(|keys| !keys.contains(' '))
    })
}

fn press(app: &mut App, key: Key, modifiers: Modifiers, at: Duration) -> Vec<Action> {
    let mut actions: Vec<Action> = app
        .key_down(KeyPress::new(key, modifiers), at)
        .into_iter()
        .collect();
    actions.extend(app.key_up(key));
    for &action in &actions {
        app.apply(action);
    }
    actions
}

fn chord(app: &mut App, held: Key, key: Key, at: Duration) -> Vec<Action> {
    let mut actions = Vec::new();
    actions.extend(app.key_down(KeyPress::new(held, Modifiers::NONE), at));
    actions.extend(app.key_down(KeyPress::new(key, Modifiers::NONE), at));
    actions.extend(app.key_up(key));
    actions.extend(app.key_up(held));
    for &action in &actions {
        app.apply(action);
    }
    actions
}

#[test]
fn ctrl_h_opens_and_closes_help_over_the_right_hand_slot_in_pc_tracker() {
    let mut app = in_the_phrase_pane(PC_TRACKER);
    let multitrack = right_slot(&app);

    let opened = press(&mut app, Key::Char('h'), Modifiers::CTRL, Duration::ZERO);

    assert_eq!(opened, [Action::ToggleHelp]);
    assert_eq!(pane_text(&app, layout::RIGHT_SLOT, 0), "HELP");

    press(
        &mut app,
        Key::Char('h'),
        Modifiers::CTRL,
        Duration::from_secs(1),
    );

    assert_eq!(right_slot(&app), multitrack);
}

#[test]
fn x_plus_h_opens_and_closes_help_over_the_right_hand_slot_in_m8_style() {
    let mut app = in_the_phrase_pane(M8_STYLE);
    let multitrack = right_slot(&app);

    let opened = chord(&mut app, Key::Char('x'), Key::Char('h'), Duration::ZERO);

    assert_eq!(opened, [Action::ToggleHelp]);
    assert_eq!(pane_text(&app, layout::RIGHT_SLOT, 0), "HELP");

    chord(
        &mut app,
        Key::Char('x'),
        Key::Char('h'),
        Duration::from_secs(1),
    );

    assert_eq!(right_slot(&app), multitrack);
}

#[test]
fn help_lists_the_phrase_panes_pc_tracker_keys() {
    let mut app = in_the_phrase_pane(PC_TRACKER);

    app.apply(Action::ToggleHelp);

    let lines = help_lines(&app);
    let expected = [
        ("MOVE", "ARROWS"),
        ("JUMP", "ALT+ARROWS"),
        ("NOTE", "ZSXDCVGBHNJM/Q2W3ER5T6Y7U"),
        ("DIGIT", "0-F"),
        ("NUDGE", "^UP/^DOWN/^SHIFT+UP/^SHIFT+DOWN"),
        ("SELECT", "SHIFT+ARROWS"),
        ("SELECT JUMP", "ALT+SHIFT+ARROWS"),
        ("COPY", "^C"),
        ("MOVE ROWS", "ALT+UP/ALT+DOWN"),
        ("PLAY", "SPACE"),
        ("NEXT PANE", "TAB"),
    ];
    for (name, keys) in expected {
        assert_eq!(keys_of(&lines, name), Some(keys), "{name} in {lines:#?}");
    }
}

#[test]
fn help_lists_the_phrase_panes_m8_style_keys() {
    let mut app = in_the_phrase_pane(M8_STYLE);

    app.apply(Action::ToggleHelp);

    let lines = help_lines(&app);
    let expected = [
        ("JUMP", "X+ARROWS"),
        ("NOTE", "Q2W3ER5T6Y7U/I9O0P"),
        ("NUDGE", "Z+RIGHT/Z+LEFT/Z+UP/Z+DOWN"),
        ("SELECT", "SHIFT+X/ARROWS"),
        ("SELECT JUMP", "X+LEFT/X+RIGHT"),
        ("COPY", "X"),
        ("CUT", "Z+X"),
        ("PASTE", "SHIFT+Z"),
        ("SCALE SPEED", "Z+T"),
        ("NEXT PANE", "TAB/SHIFT+DOWN/SHIFT+RIGHT"),
    ];
    for (name, keys) in expected {
        assert_eq!(keys_of(&lines, name), Some(keys), "{name} in {lines:#?}");
    }
}

#[test]
fn help_shows_a_key_rebound_in_config_ron_instead_of_the_presets_key() {
    let mut app = in_the_phrase_pane(r#"(version: 1, keys: {"Copy": "Ctrl+K"})"#);

    app.apply(Action::ToggleHelp);

    let lines = help_lines(&app);
    assert_eq!(keys_of(&lines, "COPY"), Some("^K"));
    assert!(
        lines.iter().all(|line| !line.ends_with(" ^C")),
        "{lines:#?}"
    );
}

const ANYWHERE: &str = "ANYWHERE";

type InThePane = fn(&str) -> App;

const PANES: [(InThePane, Area); 5] = [
    (in_the_phrase_pane, layout::RIGHT_SLOT),
    (in_the_chain_pane, layout::RIGHT_SLOT),
    (in_the_song_pane, layout::RIGHT_SLOT),
    (in_the_cart_view, layout::LEFT_AREA),
    (in_the_log, layout::LEFT_AREA),
];

fn with_help_on_each_pane(mut check: impl FnMut(&str, Vec<(String, String)>)) {
    for config in [PC_TRACKER, M8_STYLE] {
        for (in_the_pane, area) in PANES {
            let mut app = in_the_pane(config);
            app.apply(Action::ToggleHelp);
            check(config, help_entries(&app, area));
        }
    }
}

fn anywhere_section(entries: &[(String, String)]) -> &[(String, String)] {
    let heading = entries
        .iter()
        .position(|(name, _)| name == ANYWHERE)
        .unwrap_or_else(|| panic!("no {ANYWHERE} in {entries:#?}"));
    &entries[heading + 1..]
}

#[test]
fn help_ends_each_pane_list_with_the_anywhere_keys_in_the_keymaps_order() {
    let expected = anywhere_names();
    with_help_on_each_pane(|config, entries| {
        let section = anywhere_section(&entries);
        let heading = entries.len() - section.len() - 1;
        assert_eq!(entries[heading].1, "", "{entries:#?}");
        assert_eq!(entries[heading - 1].0, "PREVIOUS PANE", "{entries:#?}");
        let names: Vec<String> = section.iter().map(|(name, _)| name.clone()).collect();
        assert_eq!(names, expected, "{config} {entries:#?}");
    });
}

fn anywhere_names() -> Vec<String> {
    anywhere_keys(["", "", ""])
        .into_iter()
        .map(|(name, _)| name)
        .collect()
}

fn anywhere_keys(toggles: [&str; 3]) -> Vec<(String, String)> {
    let [cart, log, help] = toggles;
    [
        ("NEW", "^N"),
        ("OPEN", "^O"),
        ("SAVE", "^S"),
        ("SAVE AS", "^SHIFT+S"),
        ("IMPORT", "^I"),
        ("EXPORT MENU", "^E"),
        ("PURGE UNUSED", "^SHIFT+P"),
        ("QUIT", "^Q"),
        ("CART", cart),
        ("LOG", log),
        ("HELP", help),
        ("MUTE", "F1/F2/F3/F4"),
        ("SOLO", "SHIFT+F1/SHIFT+F2/SHIFT+F3/SHIFT+F4"),
        ("CLEAR MUTES AND SOLOS", "F9"),
        ("FOLLOW", "F10"),
        ("PLAY SONG", "SHIFT+SPACE"),
    ]
    .map(|(name, keys)| (name.to_owned(), keys.to_owned()))
    .to_vec()
}

#[test]
fn help_names_each_anywhere_key_by_the_presets_active_key() {
    with_help_on_each_pane(|config, entries| {
        let expected = if config == M8_STYLE {
            anywhere_keys(["X+T", "X+L", "X+H"])
        } else {
            anywhere_keys(["^T", "^L", "^H"])
        };
        assert_eq!(anywhere_section(&entries), expected, "{config}");
    });
}

#[test]
fn help_shows_a_picotron_export_key_rebound_in_config_ron() {
    for (in_the_pane, area) in PANES {
        let mut app = in_the_pane(r#"(version: 1, keys: {"PicotronExport": "Ctrl+Alt+P"})"#);

        app.apply(Action::ToggleHelp);

        let entries = help_entries(&app, area);
        let picotron_export: Vec<&String> = entries
            .iter()
            .filter(|(name, _)| name == "PICOTRON EXPORT")
            .map(|(_, keys)| keys)
            .collect();
        assert_eq!(picotron_export, ["^ALT+P"], "{entries:#?}");
        assert!(
            entries.iter().all(|(_, keys)| keys != "^SHIFT+E"),
            "{entries:#?}"
        );
    }
}

#[test]
fn help_shows_a_nekomata_export_key_bound_in_config_ron() {
    for (in_the_pane, area) in PANES {
        let mut app = in_the_pane(r#"(version: 1, keys: {"NekomataExport": "Ctrl+Alt+N"})"#);

        app.apply(Action::ToggleHelp);

        let entries = help_entries(&app, area);
        let nekomata_export: Vec<&String> = entries
            .iter()
            .filter(|(name, _)| name == "NEKOMATA EXPORT")
            .map(|(_, keys)| keys)
            .collect();
        assert_eq!(nekomata_export, ["^ALT+N"], "{entries:#?}");
    }
}

#[test]
fn help_leaves_out_every_export_that_has_no_key() {
    with_help_on_each_pane(|config, entries| {
        for export in [
            "PICO-8 EXPORT",
            "PICOTRON EXPORT",
            "C64 EXPORT",
            "NEKOMATA EXPORT",
            "NEKOMATA EXPORT TO",
        ] {
            assert!(
                entries.iter().all(|(name, _)| name != export),
                "{config} {export} {entries:#?}"
            );
        }
    });
}

#[test]
fn help_lists_the_export_menus_keys_on_the_left_while_it_is_open() {
    let mut app = in_the_song_pane(PC_TRACKER);
    app.apply(Action::ExportMenu);

    app.apply(Action::ToggleHelp);

    assert_eq!(
        help_names_over(&app, layout::LEFT_AREA),
        ["PICK", "CHOOSE", "CANCEL"]
    );
    assert_eq!(right_slot(&app)[0], "EXPORT MENU");
}

#[test]
fn help_lists_an_anywhere_key_even_where_the_pane_binds_the_same_key() {
    let mut app = in_the_cart_view(r#"(version: 1, keys: {"SuggestClaim": "Ctrl+S"})"#);

    app.apply(Action::ToggleHelp);

    let entries = help_entries(&app, layout::LEFT_AREA);
    let save = anywhere_section(&entries)
        .iter()
        .find(|(name, _)| name == "SAVE")
        .map(|(_, keys)| keys.as_str());
    assert_eq!(save, Some("^S"), "{entries:#?}");
}

#[test]
fn help_lists_mute_and_solo_once_each_with_the_keys_of_all_four_tracks() {
    with_help_on_each_pane(|config, entries| {
        for (group, keys) in [
            ("MUTE", "F1/F2/F3/F4"),
            ("SOLO", "SHIFT+F1/SHIFT+F2/SHIFT+F3/SHIFT+F4"),
        ] {
            let shown: Vec<&str> = entries
                .iter()
                .filter(|(name, _)| name == group)
                .map(|(_, keys)| keys.as_str())
                .collect();
            assert_eq!(shown, [keys], "{config} {entries:#?}");
        }
    });
}

#[test]
fn tune_name_and_the_song_row_marks_stay_out_of_the_anywhere_section() {
    let song_only = ["LOOP START", "LOOP BACK", "STOP", "TUNE NAME"];
    with_help_on_each_pane(|config, entries| {
        let section = anywhere_section(&entries);
        for name in song_only {
            assert!(
                section.iter().all(|(shown, _)| shown != name),
                "{name} in {config} {section:#?}"
            );
        }
    });
    let mut app = in_the_song_pane(PC_TRACKER);
    app.apply(Action::ToggleHelp);
    let names = help_names(&app);
    let heading = names.iter().position(|name| name == ANYWHERE).unwrap();
    for name in song_only {
        assert!(
            names[..heading].iter().any(|shown| shown == name),
            "{name} in {names:#?}"
        );
    }
}

#[test]
fn help_for_an_overlay_lists_no_anywhere_keys() {
    let overlays: [(App, Area); 8] = [
        (
            with_a_list_open(PC_TRACKER, Action::OpenProject),
            layout::LEFT_AREA,
        ),
        (
            with_a_list_open(PC_TRACKER, Action::SaveAs),
            layout::LEFT_AREA,
        ),
        (
            {
                let mut app = in_the_song_pane(PC_TRACKER);
                apply(&mut app, &[Action::ToggleHelp, Action::ChangeSpeed]);
                app
            },
            layout::RIGHT_SLOT,
        ),
        (
            in_the_midi_import_dialog(PC_TRACKER, &[]),
            layout::RIGHT_SLOT,
        ),
        (
            in_the_midi_import_dialog(PC_TRACKER, &TO_STEPS_PER_BEAT),
            layout::RIGHT_SLOT,
        ),
        (
            in_the_midi_import_dialog(PC_TRACKER, &TO_PROGRAMS),
            layout::RIGHT_SLOT,
        ),
        (
            in_the_midi_import_dialog(PC_TRACKER, &TO_DRUMS),
            layout::LEFT_AREA,
        ),
        (
            in_the_midi_import_dialog(PC_TRACKER, &TO_REVIEW),
            layout::RIGHT_SLOT,
        ),
    ];
    for (mut app, area) in overlays {
        if area_lines(&app, area)[0] != "HELP" {
            app.apply(Action::ToggleHelp);
        }
        let entries = help_entries(&app, area);
        for (name, keys) in &entries {
            assert_ne!(name, ANYWHERE, "{entries:#?}");
            let anywhere = anywhere_names().contains(name);
            let midi_import = name == "IMPORT" && keys == "ENTER";
            assert!(!anywhere || midi_import, "{name} in {entries:#?}");
        }
    }
}

#[test]
fn help_leaves_focus_alone_and_an_edit_key_still_edits_the_phrase() {
    let mut app = in_the_phrase_pane(PC_TRACKER);
    let context = app.key_context();
    let before = app.project().phrase(PhraseId::new(0)).step(0);

    app.apply(Action::ToggleHelp);
    let entered = press(&mut app, Key::Char('z'), Modifiers::NONE, Duration::ZERO);

    assert_eq!(app.key_context(), context);
    assert_eq!(entered, [Action::PianoKey(MIDDLE_C)]);
    assert_ne!(app.project().phrase(PhraseId::new(0)).step(0), before);
    assert_eq!(pane_text(&app, layout::RIGHT_SLOT, 0), "HELP");
}

#[test]
fn the_player_keeps_playing_across_opening_and_closing_help() {
    let mut app = in_the_phrase_pane(PC_TRACKER);
    apply(
        &mut app,
        &[Action::PianoKey(MIDDLE_C), Action::PlayFocusedPane],
    );
    let requests = app.take_audio_requests();
    assert!(
        matches!(
            requests.last(),
            Some(AudioRequest::Play {
                target: PlayTarget::Phrase { .. },
                ..
            })
        ),
        "{requests:?}"
    );

    apply(&mut app, &[Action::ToggleHelp, Action::ToggleHelp]);

    assert_eq!(app.take_audio_requests(), []);
}

#[test]
fn a_log_that_opens_on_its_own_closes_help() {
    let mut app = in_the_phrase_pane(PC_TRACKER);
    app.apply(Action::ToggleHelp);

    app.report(
        Report::failure("EXPORT FAILED")
            .with_items(vec![LogItem::new(Severity::Failure, "TOO MANY SFX")]),
    );

    assert_eq!(pane_text(&app, layout::RIGHT_SLOT, 0), "LOG");
    app.apply(Action::ToggleLog);
    assert_ne!(pane_text(&app, layout::RIGHT_SLOT, 0), "HELP");
}

#[test]
fn help_lists_the_chain_panes_pc_tracker_keys() {
    let mut app = in_the_chain_pane(PC_TRACKER);

    app.apply(Action::ToggleHelp);

    assert_lists(
        &app,
        &[
            ("MOVE", "ARROWS"),
            ("JUMP", "ALT+ARROWS"),
            ("DIGIT", "0-F"),
            ("NUDGE", "^UP/^DOWN/^SHIFT+UP/^SHIFT+DOWN"),
            ("CLEAR", "DEL"),
            ("SELECT", "SHIFT+ARROWS"),
            ("COPY", "^C"),
            ("PASTE", "^V"),
            ("CLONE", "^D"),
            ("NEW UNUSED", "^SHIFT+N"),
            ("MOVE ROWS", "ALT+UP/ALT+DOWN"),
            ("CHANGE SPEED", "^SHIFT+T"),
            ("SCALE SPEED", "ALT+T"),
            ("PLAY", "SPACE"),
            ("NEXT PANE", "TAB"),
        ],
    );
}

#[test]
fn help_lists_the_chain_panes_m8_style_keys() {
    let mut app = in_the_chain_pane(M8_STYLE);

    app.apply(Action::ToggleHelp);

    assert_lists(
        &app,
        &[
            ("JUMP", "X+ARROWS"),
            ("NUDGE", "Z+RIGHT/Z+LEFT/Z+UP/Z+DOWN"),
            ("SELECT", "SHIFT+X/ARROWS"),
            ("COPY", "X"),
            ("CUT", "Z+X"),
            ("PASTE", "SHIFT+Z"),
            ("CLONE", "Z"),
            ("NEW UNUSED", "DOUBLE-TAP Z"),
            ("MOVE ROWS", "X+UP/X+DOWN"),
            ("SCALE SPEED", "Z+T"),
            ("NEXT PANE", "TAB/SHIFT+DOWN/SHIFT+RIGHT"),
        ],
    );
}

#[test]
fn help_lists_the_song_panes_pc_tracker_keys() {
    let mut app = in_the_song_pane(PC_TRACKER);

    app.apply(Action::ToggleHelp);

    assert_lists(
        &app,
        &[
            ("MOVE", "ARROWS"),
            ("JUMP", "ALT+UP/ALT+DOWN"),
            ("DIGIT", "0-F"),
            ("SELECT JUMP", "ALT+SHIFT+UP/ALT+SHIFT+DOWN"),
            ("CLONE", "^D"),
            ("DEEP CLONE", "^SHIFT+D"),
            ("NEW UNUSED", "^SHIFT+N"),
            ("LOOP START", "^R"),
            ("LOOP BACK", "^SHIFT+R"),
            ("STOP", "^P"),
            ("TUNE NAME", "ALT+N"),
            ("CHANGE SPEED", "^SHIFT+T"),
            ("SCALE SPEED", "ALT+T"),
            ("PLAY", "SPACE"),
        ],
    );
}

#[test]
fn help_lists_the_song_panes_m8_style_keys() {
    let mut app = in_the_song_pane(M8_STYLE);

    app.apply(Action::ToggleHelp);

    assert_lists(
        &app,
        &[
            ("JUMP", "X+UP/X+DOWN"),
            ("COPY", "X"),
            ("CLONE", "Z"),
            ("DEEP CLONE", "^SHIFT+D"),
            ("NEW UNUSED", "DOUBLE-TAP Z"),
            ("LOOP START", "X+R"),
            ("LOOP BACK", "X+B"),
            ("STOP", "X+P"),
            ("TUNE NAME", "X+N"),
            ("SCALE SPEED", "Z+T"),
        ],
    );
}

#[test]
fn only_the_song_pane_lists_deep_clone_and_the_song_row_marks() {
    for in_the_pane in [in_the_phrase_pane, in_the_chain_pane] {
        let mut app = in_the_pane(PC_TRACKER);

        app.apply(Action::ToggleHelp);

        let names = help_names(&app);
        for name in ["DEEP CLONE", "LOOP START", "LOOP BACK", "STOP", "TUNE NAME"] {
            assert!(
                !names.iter().any(|shown| shown == name),
                "{name} in {names:#?}"
            );
        }
    }
}

#[test]
fn moving_focus_with_help_open_changes_the_list_to_the_new_panes_keys() {
    for config in [PC_TRACKER, M8_STYLE] {
        let mut app = in_the_phrase_pane(config);
        app.apply(Action::ToggleHelp);
        let phrase = help_lines(&app);
        assert!(help_names(&app).contains(&"NOTE".to_owned()), "{phrase:#?}");

        app.apply(Action::FocusNext);
        let chain = help_lines(&app);
        let names = help_names(&app);
        assert!(!names.contains(&"NOTE".to_owned()), "{names:#?}");
        assert!(names.contains(&"NEW UNUSED".to_owned()), "{names:#?}");
        assert!(!names.contains(&"LOOP START".to_owned()), "{names:#?}");

        app.apply(Action::FocusNext);
        let names = help_names(&app);
        assert!(names.contains(&"LOOP START".to_owned()), "{names:#?}");

        app.apply(Action::FocusPrevious);
        assert_eq!(help_lines(&app), chain);

        app.apply(Action::FocusPrevious);
        assert_eq!(help_lines(&app), phrase);
    }
}

#[test]
fn help_shows_keys_rebound_in_config_ron_in_the_chain_and_song_panes() {
    let config = r#"(version: 1, keys: {"Clone": "Ctrl+K", "ToggleLoopStart": "Ctrl+J"})"#;
    for (in_the_pane, rebound) in [
        (in_the_chain_pane as fn(&str) -> App, vec![("CLONE", "^K")]),
        (
            in_the_song_pane,
            vec![("CLONE", "^K"), ("LOOP START", "^J")],
        ),
    ] {
        let mut app = in_the_pane(config);

        app.apply(Action::ToggleHelp);

        assert_lists(&app, &rebound);
        let lines = help_lines(&app);
        for replaced in [" ^D", " ^R"] {
            assert!(
                lines.iter().all(|line| !line.ends_with(replaced)),
                "{replaced} in {lines:#?}"
            );
        }
    }
}

#[test]
fn help_hides_while_the_multitrack_has_focus_and_shows_again_on_a_left_pane() {
    for config in [PC_TRACKER, M8_STYLE] {
        let mut app = in_the_multitrack(config);
        let panes = left_area(&app);
        let multitrack = right_slot(&app);

        app.apply(Action::ToggleHelp);

        assert_eq!(left_area(&app), panes);
        assert_eq!(right_slot(&app), multitrack);

        app.apply(Action::FocusNext);

        assert!(help_names(&app).contains(&"NOTE".to_owned()));
    }
}

#[test]
fn toggle_help_in_the_multitrack_still_opens_and_closes_help() {
    let mut app = in_the_multitrack(PC_TRACKER);

    apply(&mut app, &[Action::ToggleHelp, Action::ToggleHelp]);
    app.apply(Action::FocusPrevious);

    assert_ne!(pane_text(&app, layout::RIGHT_SLOT, 0), "HELP");

    apply(&mut app, &[Action::FocusNext, Action::ToggleHelp]);
    app.apply(Action::FocusPrevious);

    assert!(help_names(&app).contains(&"LOOP START".to_owned()));
}

#[test]
fn help_opens_over_the_left_area_from_the_cart_view_and_lists_its_keys() {
    for config in [PC_TRACKER, M8_STYLE] {
        let mut app = in_the_cart_view(config);
        let cart_view = right_slot(&app);

        app.apply(Action::ToggleHelp);

        assert_eq!(right_slot(&app), cart_view);
        assert_lists_on_the_left(
            &app,
            &[
                ("MOVE", "UP/DOWN"),
                ("DIGIT", "0-F"),
                ("DASH", "-"),
                ("BACKSPACE", "BACKSPACE"),
                ("SUGGEST CLAIM", "="),
                ("CONFIRM", "ENTER"),
                ("CANCEL", "ESC"),
            ],
        );
    }
}

#[test]
fn help_opens_over_the_left_area_from_the_log_and_lists_its_keys() {
    for config in [PC_TRACKER, M8_STYLE] {
        let mut app = in_the_log(config);
        let log = right_slot(&app);

        app.apply(Action::ToggleHelp);

        assert_eq!(right_slot(&app), log);
        assert_lists_on_the_left(&app, &[("MOVE", "UP/DOWN")]);
        let names = help_names_over(&app, layout::LEFT_AREA);
        assert!(names.contains(&"CONFIRM".to_owned()), "{names:#?}");
        assert!(names.contains(&"CANCEL".to_owned()), "{names:#?}");
    }
}

#[test]
fn focus_crossing_sides_moves_help_to_the_other_half() {
    for config in [PC_TRACKER, M8_STYLE] {
        let mut app = in_the_cart_view(config);
        app.apply(Action::FocusPrevious);
        let panes = left_area(&app);
        app.apply(Action::ToggleHelp);
        assert_eq!(left_area(&app), panes);
        let cart_view_under_help = help_lines(&app);

        app.apply(Action::FocusNext);
        assert_eq!(left_area(&app)[0], "HELP");
        assert_ne!(pane_text(&app, layout::RIGHT_SLOT, 0), "HELP");
        assert!(help_names_over(&app, layout::LEFT_AREA).contains(&"SUGGEST CLAIM".to_owned()));

        app.apply(Action::FocusNext);
        assert_eq!(pane_text(&app, layout::RIGHT_SLOT, 0), "HELP");
        assert_ne!(left_area(&app)[0], "HELP");
        assert!(help_names(&app).contains(&"NOTE".to_owned()));

        app.apply(Action::FocusPrevious);
        assert_eq!(left_area(&app)[0], "HELP");
        assert_ne!(pane_text(&app, layout::RIGHT_SLOT, 0), "HELP");

        app.apply(Action::FocusPrevious);
        assert_eq!(help_lines(&app), cart_view_under_help);
        assert_eq!(left_area(&app), panes);
    }
}

#[test]
fn opening_the_cart_view_with_help_open_moves_help_to_the_left() {
    for config in [PC_TRACKER, M8_STYLE] {
        let mut app = in_the_song_pane(config);
        app.apply(Action::ToggleHelp);
        let context = in_the_cart_view(config).key_context();

        app.apply(Action::ToggleCart);

        assert_eq!(pane_text(&app, layout::RIGHT_SLOT, 0), "CART");
        assert_eq!(left_area(&app)[0], "HELP");
        assert!(help_names_over(&app, layout::LEFT_AREA).contains(&"SUGGEST CLAIM".to_owned()));
        assert_eq!(app.key_context(), context);
    }
}

#[test]
fn closing_help_on_the_left_shows_the_phrase_and_chain_and_song_panes_as_they_were() {
    for in_the_view in [in_the_cart_view, in_the_log] {
        let mut app = in_the_view(PC_TRACKER);
        let panes = left_area(&app);
        let view = right_slot(&app);

        app.apply(Action::ToggleHelp);
        assert_eq!(left_area(&app)[0], "HELP");
        app.apply(Action::ToggleHelp);

        assert_eq!(left_area(&app), panes);
        assert_eq!(right_slot(&app), view);
    }
}

#[test]
fn closing_help_on_the_right_shows_the_cart_view_or_the_log_as_it_was() {
    for in_the_view in [in_the_cart_view, in_the_log] {
        let mut app = in_the_view(PC_TRACKER);
        app.apply(Action::Move(Direction::Down));
        app.apply(Action::FocusPrevious);
        let view = right_slot(&app);

        app.apply(Action::ToggleHelp);
        assert_eq!(pane_text(&app, layout::RIGHT_SLOT, 0), "HELP");
        app.apply(Action::ToggleHelp);

        assert_eq!(right_slot(&app), view);
    }
}

#[test]
fn help_on_the_left_leaves_focus_alone_and_the_cart_view_cursor_still_moves() {
    let mut app = in_the_cart_view(PC_TRACKER);
    let context = app.key_context();
    let cart_view = right_slot(&app);

    app.apply(Action::ToggleHelp);
    app.apply(Action::Move(Direction::Down));

    assert_eq!(app.key_context(), context);
    assert_ne!(right_slot(&app), cart_view);
    assert_eq!(left_area(&app)[0], "HELP");
}

#[test]
fn the_player_keeps_playing_as_help_moves_between_halves() {
    let mut app = in_the_multitrack(PC_TRACKER);
    app.apply(Action::PlayFocusedPane);
    let requests = app.take_audio_requests();
    assert!(
        matches!(
            requests.last(),
            Some(AudioRequest::Play {
                target: PlayTarget::Song { .. },
                ..
            })
        ),
        "{requests:?}"
    );

    apply(
        &mut app,
        &[
            Action::ToggleHelp,
            Action::FocusNext,
            Action::FocusPrevious,
            Action::ToggleCart,
            Action::ToggleHelp,
        ],
    );

    assert_eq!(app.take_audio_requests(), []);
}

#[test]
fn help_on_the_left_meets_a_plain_right_separator() {
    let mut app = in_the_cart_view(PC_TRACKER);

    app.apply(Action::ToggleHelp);

    let dump = app.grid().text_dump();
    let separators: String = dump
        .lines()
        .take(layout::RIGHT_SLOT.rows)
        .map(|line| line.chars().nth(layout::LEFT_AREA.width).unwrap_or(' '))
        .collect();
    assert_eq!(separators, "│".repeat(layout::RIGHT_SLOT.rows));
}

const REBOUND_ANSWERS: &str =
    r#"(version: 1, keys: {"Confirm": "F12", "Cancel": "F11", "MoveUp": "Ctrl+W"})"#;

fn list_one_project(app: &mut App) {
    app.take_file_requests();
    app.receive_file(FileResponse::Listed {
        directory: PathBuf::from("."),
        entries: vec![DirectoryEntry {
            name: "song.ptrk".to_owned(),
            is_directory: false,
        }],
    });
}

fn with_a_list_open(config: &str, open: Action) -> App {
    let mut app = in_the_phrase_pane(config);
    app.apply(open);
    list_one_project(&mut app);
    app
}

#[test]
fn help_lists_the_open_lists_keys_over_the_left_area() {
    let mut app = with_a_list_open(REBOUND_ANSWERS, Action::OpenProject);
    let list = right_slot(&app);

    app.apply(Action::ToggleHelp);

    assert_eq!(right_slot(&app), list);
    assert_lists_on_the_left(
        &app,
        &[("PICK", "^W/DOWN"), ("CHOOSE", "F12"), ("CANCEL", "F11")],
    );
    let names = help_names_over(&app, layout::LEFT_AREA);
    assert!(!names.contains(&"NOTE".to_owned()), "{names:#?}");
}

#[test]
fn help_lists_the_save_lists_keys_over_the_left_area() {
    let mut app = with_a_list_open(M8_STYLE, Action::SaveAs);
    let list = right_slot(&app);

    app.apply(Action::ToggleHelp);

    assert_eq!(right_slot(&app), list);
    assert_lists_on_the_left(
        &app,
        &[
            ("PICK", "UP/DOWN"),
            ("BACKSPACE", "BACKSPACE"),
            ("CHOOSE", "ENTER"),
            ("CANCEL", "ESC"),
        ],
    );
}

#[test]
fn closing_the_list_brings_help_back_to_the_focused_panes_keys() {
    let mut app = with_a_list_open(PC_TRACKER, Action::OpenProject);
    app.apply(Action::ToggleHelp);

    app.apply(Action::Cancel);

    assert_ne!(left_area(&app)[0], "HELP");
    assert!(help_names(&app).contains(&"NOTE".to_owned()));
}

#[test]
fn help_lists_the_speed_entrys_keys_during_change_speed_and_scale_speed() {
    for ask in [Action::ChangeSpeed, Action::ScaleSpeed] {
        let mut app = in_the_song_pane(REBOUND_ANSWERS);
        app.apply(Action::ToggleHelp);

        app.apply(ask);

        assert_lists(
            &app,
            &[
                ("DIGIT", "0-F"),
                ("BACKSPACE", "BACKSPACE"),
                ("APPLY", "F12"),
                ("CANCEL", "F11"),
            ],
        );
        let names = help_names(&app);
        assert!(!names.contains(&"CLONE".to_owned()), "{names:#?}");

        app.apply(Action::Cancel);

        assert!(help_names(&app).contains(&"CLONE".to_owned()));
    }
}

const KICK: u8 = 36;
const TO_STEPS_PER_BEAT: [Action; 1] = [Action::Confirm];
const TO_PROGRAMS: [Action; 2] = [Action::Confirm, Action::Confirm];
const TO_DRUMS: [Action; 3] = [Action::Confirm, Action::Confirm, Action::SwitchMidiTable];
const TO_REVIEW: [Action; 3] = [Action::Confirm, Action::Confirm, Action::Confirm];

fn in_the_midi_import_dialog(config: &str, to_step: &[Action]) -> App {
    let mut app = launched(App::new(), config);
    let band =
        Song::new()
            .note(0, TICKS_PER_STEP, 1, 60, 127)
            .note(0, TICKS_PER_STEP, 10, KICK, 127);
    app.start_midi_import("song.mid", &band.bytes());
    apply(&mut app, to_step);
    app.apply(Action::ToggleHelp);
    app
}

#[test]
fn help_lists_the_keys_of_the_midi_import_voices_step() {
    let app = in_the_midi_import_dialog(REBOUND_ANSWERS, &[]);

    assert_lists(
        &app,
        &[
            ("PICK", "^W/DOWN"),
            ("TICK", "SPACE"),
            ("TICK SOURCE", "S"),
            ("NEXT", "F12"),
            ("CANCEL", "F11"),
        ],
    );
}

#[test]
fn help_lists_the_keys_of_the_midi_import_steps_per_beat_step() {
    let app = in_the_midi_import_dialog(REBOUND_ANSWERS, &TO_STEPS_PER_BEAT);

    assert_lists(&app, &[("NEXT", "F12"), ("BACK", "F11")]);
    assert_eq!(
        help_names(&app),
        ["PICK", "NEXT", "BACK"],
        "{:#?}",
        help_lines(&app)
    );
}

#[test]
fn help_lists_the_keys_of_the_midi_import_programs_table() {
    let app = in_the_midi_import_dialog(PC_TRACKER, &TO_PROGRAMS);

    assert_lists(
        &app,
        &[
            ("PICK", "UP/DOWN"),
            ("INSTRUMENT", "LEFT/RIGHT"),
            ("TABLE", "TAB"),
            ("RESET", "R"),
            ("RESET ALL", "SHIFT+R"),
            ("NEXT", "ENTER"),
            ("BACK", "ESC"),
        ],
    );
    assert!(!help_names(&app).contains(&"EFFECT".to_owned()));
}

#[test]
fn help_lists_the_keys_of_the_midi_import_drum_kit_over_the_left_area() {
    let app = in_the_midi_import_dialog(M8_STYLE, &TO_DRUMS);

    assert_ne!(pane_text(&app, layout::RIGHT_SLOT, 0), "HELP");
    assert_lists_on_the_left(
        &app,
        &[
            ("PICK", "UP/DOWN"),
            ("INSTRUMENT", "LEFT/RIGHT"),
            ("NOTE", "Z+DOWN/Z+UP"),
            ("EFFECT", "F"),
            ("TABLE", "TAB"),
            ("RESET", "Z+X"),
            ("RESET ALL", "SHIFT+R"),
            ("NEXT", "ENTER"),
            ("BACK", "ESC"),
        ],
    );
}

#[test]
fn help_lists_the_keys_of_the_midi_import_review_step() {
    let app = in_the_midi_import_dialog(REBOUND_ANSWERS, &TO_REVIEW);

    assert_lists(
        &app,
        &[("SCROLL", "^W/DOWN"), ("IMPORT", "F12"), ("BACK", "F11")],
    );
}

#[test]
fn closing_the_midi_import_dialog_brings_help_back_to_the_focused_panes_keys() {
    let mut app = in_the_midi_import_dialog(PC_TRACKER, &[]);

    app.apply(Action::Cancel);

    assert!(help_names(&app).contains(&"LOOP START".to_owned()));
}

#[test]
fn help_shows_rebound_confirm_and_cancel_keys_while_typing_the_claim_text() {
    let mut app = in_the_cart_view(REBOUND_ANSWERS);
    app.apply(Action::Move(Direction::Down));

    app.apply(Action::ToggleHelp);

    assert_lists_on_the_left(
        &app,
        &[("DIGIT", "0-F"), ("CONFIRM", "F12"), ("CANCEL", "F11")],
    );
}

#[test]
fn help_hides_while_the_save_lists_overwrite_question_is_open() {
    let mut app = with_a_list_open(PC_TRACKER, Action::SaveAs);
    apply(
        &mut app,
        &[
            Action::TypeChar('s'),
            Action::TypeChar('o'),
            Action::TypeChar('n'),
            Action::TypeChar('g'),
            Action::Confirm,
        ],
    );
    assert!(
        status_line(&app).contains("EXISTS"),
        "{}",
        status_line(&app)
    );

    app.apply(Action::ToggleHelp);

    assert_ne!(left_area(&app)[0], "HELP");
    assert_ne!(pane_text(&app, layout::RIGHT_SLOT, 0), "HELP");

    app.apply(Action::Cancel);

    assert_eq!(left_area(&app)[0], "HELP");
}

fn assert_launch_announces(config: &str, help_key: &str) {
    let mut app = launched(App::new(), config);

    assert!(
        status_line(&app).starts_with(&format!("{help_key} HELP")),
        "{}",
        status_line(&app)
    );
    let_the_notice_fade(&mut app);
    assert!(!status_line(&app).contains("HELP"), "{}", status_line(&app));
}

#[test]
fn launch_announces_the_help_key_in_a_fading_notice() {
    assert_launch_announces(PC_TRACKER, "^H");
    assert_launch_announces(M8_STYLE, "X+H");
}

#[test]
fn the_launch_notice_names_a_rebound_help_key() {
    assert_launch_announces(r#"(version: 1, keys: {"ToggleHelp": "Ctrl+K"})"#, "^K");
}

#[test]
fn a_settings_report_at_launch_stays_and_the_help_notice_follows_it() {
    let mut app = launched(App::new(), r#"(version: 1, keys: {"Sav": "Ctrl+W"})"#);

    assert!(
        status_line(&app).starts_with("! CONFIG.RON: IGNORED 1 KEY"),
        "{}",
        status_line(&app)
    );
    app.apply(Action::Cancel);
    assert!(
        status_line(&app).starts_with("^H HELP"),
        "{}",
        status_line(&app)
    );
}

#[test]
fn the_launch_notice_stays_out_of_the_log() {
    let mut app = launched(App::new(), PC_TRACKER);

    app.apply(Action::ToggleLog);

    let log: Vec<String> = (0..layout::RIGHT_SLOT.rows)
        .map(|line| pane_text(&app, layout::RIGHT_SLOT, line))
        .collect();
    assert!(!log.iter().any(|line| line.contains("HELP")), "{log:?}");
}
