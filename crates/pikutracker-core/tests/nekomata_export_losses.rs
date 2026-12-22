mod nekomata_support;
mod picotron_support;
mod support;

use nekomata_support::{Disk, GAME, in_game, log_items, nekomata_export_into, opened};
use picotron_support::{note, project_playing};
use pikutracker_core::app::{Action, App, Direction, KeyContext, layout};
use pikutracker_core::project::{PhraseId, Project};
use support::{pane_text, status_line};

const SONG: &str = "songs/song.lua";

fn playing_filters() -> Project {
    let mut project = project_playing(
        &[
            (0, &[note(12, 0, 5)]),
            (1, &[note(14, 2, 5)]),
            (2, &[note(16, 2, 5)]),
        ],
        &[
            [Some(2), Some(0), None, None],
            [Some(0), None, Some(1), None],
            [Some(1), None, None, None],
        ],
    );
    let filters = project.phrase_mut(PhraseId::new(0)).filters_mut();
    filters.set_noiz(true);
    filters.set_reverb(2);
    let filters = project.phrase_mut(PhraseId::new(1)).filters_mut();
    filters.set_buzz(true);
    filters.set_detune(1);
    filters.set_dampen(2);
    project
}

fn exported_in_app(project: &Project) -> (App, Disk) {
    let mut disk = Disk::nekomata_project();
    let mut app = opened(project, "song.ptrk", &mut disk);
    nekomata_export_into(&mut app, &mut disk, GAME);
    (app, disk)
}

#[test]
fn each_phrase_filter_in_use_is_one_loss_naming_the_phrase_and_the_filter() {
    let (mut app, _) = exported_in_app(&playing_filters());

    assert_eq!(
        log_items(&mut app),
        [
            "PHRASE 00 LOSES NOIZ ENTER GO TO PHRASE",
            "PHRASE 00 LOSES REVERB ENTER GO TO PHRASE",
            "PHRASE 01 LOSES BUZZ ENTER GO TO PHRASE",
            "PHRASE 01 LOSES DETUNE ENTER GO TO PHRASE",
            "PHRASE 01 LOSES DAMPEN ENTER GO TO PHRASE",
        ]
    );
}

#[test]
fn losses_do_not_stop_the_export_and_the_done_message_counts_them() {
    let (app, disk) = exported_in_app(&playing_filters());

    disk.song(&in_game(SONG));
    assert!(
        status_line(&app).starts_with("! EXPORTED TO GAME: 5 LOSSES."),
        "{}",
        status_line(&app)
    );
}

#[test]
fn selecting_a_filter_loss_jumps_to_its_phrase() {
    let (mut app, _) = exported_in_app(&playing_filters());
    log_items(&mut app);
    app.apply(Action::FocusNext);
    for _ in 0..3 {
        app.apply(Action::Move(Direction::Down));
    }

    app.apply(Action::Confirm);

    assert_eq!(app.key_context(), KeyContext::PhrasePitch);
    assert!(
        pane_text(&app, layout::PHRASE, 0).starts_with("PHRASE 01"),
        "{}",
        pane_text(&app, layout::PHRASE, 0)
    );
}

#[test]
fn no_filter_changes_a_shared_instrument_file() {
    let unfiltered = project_playing(
        &[(0, &[note(12, 0, 5)]), (1, &[note(14, 2, 5)])],
        &[[Some(0), Some(1), None, None]],
    );
    let mut filtered = unfiltered.clone();
    let filters = filtered.phrase_mut(PhraseId::new(0)).filters_mut();
    filters.set_noiz(true);
    filters.set_reverb(2);

    let (_, plain) = exported_in_app(&unfiltered);
    let (_, lossy) = exported_in_app(&filtered);

    for file in ["instruments/song_triangle.lua", "instruments/song_saw.lua"] {
        assert_eq!(
            lossy.written_file(&in_game(file)),
            plain.written_file(&in_game(file)),
            "{file}"
        );
    }
}
