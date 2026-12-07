mod picotron_support;
mod support;

use picotron_support::{
    CART_NAME, mark, new_picotron_cart, note, picotron_export, project_playing, with_target,
};
use pikutracker_core::app::{Action, App, Direction, layout};
use pikutracker_core::picotron_cart::PicotronCart;
use pikutracker_core::project::{ChainId, Project, SongRowMarks};
use support::{apply, status_line};

const DOWN: Action = Action::Move(Direction::Down);
const STOP: SongRowMarks = SongRowMarks {
    loop_start: false,
    loop_back: false,
    stop: true,
};

fn two_tunes() -> Project {
    let mut project = project_playing(
        &[
            (0, &[note(12, 0, 5)]),
            (1, &[note(13, 0, 5)]),
            (2, &[note(14, 0, 5)]),
            (3, &[note(15, 0, 5)]),
        ],
        &[
            [Some(0), None, None, None],
            [Some(1), None, None, None],
            [Some(2), None, None, None],
            [Some(3), None, None, None],
        ],
    );
    mark(&mut project, 1, STOP);
    project
}

fn type_text(app: &mut App, text: &str) {
    for ch in text.chars() {
        app.apply(Action::TypeChar(ch));
    }
}

fn name_tune(app: &mut App, name: &str) {
    app.apply(Action::NameTune);
    for _ in 0..20 {
        app.apply(Action::Backspace);
    }
    type_text(app, name);
    app.apply(Action::Confirm);
}

fn names(app: &App) -> Vec<Option<String>> {
    let project = app.project();
    project
        .tunes()
        .into_iter()
        .map(|tune| project.tune_name(tune.first_row()).map(str::to_owned))
        .collect()
}

#[test]
fn a_tune_is_named_from_any_of_its_rows_and_the_name_goes_on_its_first_row() {
    let mut app = App::with_project(two_tunes());

    apply(&mut app, &[DOWN, DOWN, DOWN]);
    name_tune(&mut app, "boss");

    assert_eq!(names(&app), [None, Some("boss".to_owned())]);
    assert_eq!(app.project().tune_name(3), None);
    assert_eq!(app.project().tune_name(2), Some("boss"));
}

#[test]
fn the_name_entry_sits_on_the_status_line_with_the_tunes_current_name() {
    let mut app = App::with_project(two_tunes());
    name_tune(&mut app, "intro");

    app.apply(Action::NameTune);
    app.apply(Action::TypeChar('x'));

    assert!(
        status_line(&app).starts_with("TUNE 1 NAME: INTROX_"),
        "{}",
        status_line(&app)
    );
    assert!(status_line(&app).contains("ENTER NAME  ESC CANCEL"));
}

fn song_line(app: &App, line: usize) -> String {
    support::pane_text(app, layout::SONG, line)
}

#[test]
fn the_gutter_shows_the_start_of_a_name_on_its_tunes_first_row() {
    let mut app = App::with_project(two_tunes());
    apply(&mut app, &[DOWN, DOWN]);
    name_tune(&mut app, "boss");

    let rows: Vec<String> = (2..6).map(|line| song_line(&app, line)).collect();

    assert_eq!(
        rows,
        [
            "00  00 -- -- --",
            "01| 01 -- -- --",
            "02 [02]-- -- -- BOS",
            "03  03 -- -- --",
        ]
    );
}

#[test]
fn the_song_title_shows_the_whole_name_of_the_tune_under_the_cursor() {
    let mut app = App::with_project(two_tunes());
    apply(&mut app, &[DOWN, DOWN]);
    name_tune(&mut app, "boss_fight-two");

    app.apply(DOWN);
    assert_eq!(song_line(&app, 0), "SONG BOSS_FIGHT-TWO");

    apply(
        &mut app,
        &[Action::Move(Direction::Up), Action::Move(Direction::Up)],
    );
    assert_eq!(song_line(&app, 0), "SONG");
}

#[test]
fn setting_changing_and_clearing_a_name_are_each_one_undoable_edit() {
    let mut app = App::with_project(two_tunes());
    name_tune(&mut app, "intro");
    name_tune(&mut app, "opening");
    name_tune(&mut app, "");
    assert_eq!(names(&app), [None, None]);

    app.apply(Action::Undo);
    assert_eq!(names(&app), [Some("opening".to_owned()), None]);
    app.apply(Action::Undo);
    assert_eq!(names(&app), [Some("intro".to_owned()), None]);
    app.apply(Action::Undo);
    assert_eq!(names(&app), [None, None]);
    assert!(!app.has_unsaved_changes());

    app.apply(Action::Redo);
    assert_eq!(names(&app), [Some("intro".to_owned()), None]);
}

#[test]
fn esc_leaves_the_name_as_it_was() {
    let mut app = App::with_project(two_tunes());
    name_tune(&mut app, "intro");

    app.apply(Action::NameTune);
    type_text(&mut app, "abc");
    app.apply(Action::Cancel);

    assert_eq!(names(&app), [Some("intro".to_owned()), None]);
}

#[test]
fn a_name_keeps_to_lower_case_letters_digits_dashes_and_underscores() {
    let mut app = App::with_project(two_tunes());

    name_tune(&mut app, "Boss Fight.2-b_");

    assert_eq!(names(&app), [Some("bossfight2-b_".to_owned()), None]);
}

#[test]
fn a_name_is_at_most_fourteen_characters() {
    let mut app = App::with_project(two_tunes());

    name_tune(&mut app, "abcdefghijklmnopq");

    assert_eq!(names(&app), [Some("abcdefghijklmn".to_owned()), None]);
}

#[test]
fn a_song_row_outside_every_tune_has_no_name_to_set() {
    let mut app = App::with_project(two_tunes());
    apply(&mut app, &[DOWN, DOWN, DOWN, DOWN, Action::NameTune]);

    assert!(
        status_line(&app).starts_with("NO TUNE HERE"),
        "{}",
        status_line(&app)
    );
}

#[test]
fn deleting_the_mark_between_two_tunes_keeps_the_first_name_and_drops_the_second_in_one_edit() {
    let mut app = App::with_project(two_tunes());
    name_tune(&mut app, "intro");
    apply(&mut app, &[DOWN, DOWN]);
    name_tune(&mut app, "boss");

    apply(&mut app, &[Action::Move(Direction::Up), Action::ToggleStop]);
    assert_eq!(names(&app), [Some("intro".to_owned())]);
    assert_eq!(app.project().tune_name(2), None);

    app.apply(Action::Undo);
    assert_eq!(
        names(&app),
        [Some("intro".to_owned()), Some("boss".to_owned())]
    );
}

#[test]
fn adding_a_mark_inside_a_named_tune_leaves_the_second_part_unnamed() {
    let mut app = App::with_project(two_tunes());
    apply(&mut app, &[DOWN, DOWN]);
    name_tune(&mut app, "boss");

    app.apply(Action::ToggleStop);

    assert_eq!(names(&app), [None, Some("boss".to_owned()), None]);
}

#[test]
fn a_split_then_merge_does_not_bring_back_a_dropped_name() {
    let mut app = App::with_project(two_tunes());
    apply(&mut app, &[DOWN, DOWN]);
    name_tune(&mut app, "boss");
    apply(&mut app, &[Action::Move(Direction::Up), Action::ToggleStop]);

    app.apply(Action::ToggleStop);

    assert_eq!(names(&app), [None, None]);
}

#[test]
fn inserting_and_deleting_song_rows_shift_names_with_the_rows() {
    let mut app = App::with_project(two_tunes());
    apply(&mut app, &[DOWN, DOWN]);
    name_tune(&mut app, "boss");
    apply(&mut app, &[Action::Move(Direction::Up), Action::InsertRow]);

    assert_eq!(app.project().tune_name(3), Some("boss"));
    assert_eq!(app.project().tune_name(2), None);

    app.apply(Action::DeleteRow);
    assert_eq!(app.project().tune_name(2), Some("boss"));

    app.apply(Action::Undo);
    assert_eq!(app.project().tune_name(3), Some("boss"));
}

#[test]
fn deleting_the_first_row_of_a_named_tune_takes_its_name_as_it_takes_its_marks() {
    let mut app = App::with_project(two_tunes());
    apply(&mut app, &[DOWN, DOWN]);
    name_tune(&mut app, "boss");

    app.apply(Action::DeleteRow);

    assert_eq!(names(&app), [None, None]);
}

#[test]
fn moving_song_rows_leaves_a_name_on_its_song_row() {
    let mut app = App::with_project(two_tunes());
    apply(&mut app, &[DOWN, DOWN]);
    name_tune(&mut app, "boss");

    apply(
        &mut app,
        &[Action::StartSelection, Action::MoveRows { up: false }],
    );

    assert_eq!(app.project().song_cell(3, 0), Some(ChainId::new(2)));
    assert_eq!(app.project().tune_name(2), Some("boss"));
    assert_eq!(app.project().tune_name(3), None);
}

fn music_files(cart: &[u8]) -> Vec<String> {
    PicotronCart::read(cart)
        .unwrap()
        .sections()
        .iter()
        .map(|section| section.path().to_owned())
        .filter(|path| path.ends_with(".sfx"))
        .collect()
}

#[test]
fn picotron_export_writes_a_named_tune_as_n_underscore_name() {
    let mut app = with_target(two_tunes(), CART_NAME);
    apply(&mut app, &[DOWN, DOWN]);
    name_tune(&mut app, "boss_fight");

    let cart = picotron_export(&mut app, &new_picotron_cart());

    assert_eq!(music_files(&cart), ["sfx/1.sfx", "sfx/2_boss_fight.sfx"]);
}

#[test]
fn renaming_a_tune_and_exporting_again_deletes_its_unedited_old_file() {
    let mut app = with_target(two_tunes(), CART_NAME);
    apply(&mut app, &[DOWN, DOWN]);
    name_tune(&mut app, "boss");
    let cart = picotron_export(&mut app, &new_picotron_cart());
    name_tune(&mut app, "boss_fight");

    let again = picotron_export(&mut app, &cart);

    assert_eq!(music_files(&again), ["sfx/1.sfx", "sfx/2_boss_fight.sfx"]);
    let owned: Vec<&str> = app
        .project()
        .picotron_target()
        .unwrap()
        .owned_files
        .iter()
        .map(|file| file.name.as_str())
        .collect();
    assert_eq!(owned, ["sfx/1.sfx", "sfx/2_boss_fight.sfx"]);
}
