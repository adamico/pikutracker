mod c64_support;
mod picotron_support;
mod support;

use c64_support::{exported_in_app, exported_song, log_items};
use picotron_support::{note, project_playing};
use pikutracker_core::app::{Action, Direction, KeyContext, layout};
use pikutracker_core::project::Project;
use support::{pane_text, status_line};

fn playing_on_track_4() -> Project {
    project_playing(
        &[
            (0, &[note(12, 0, 5)]),
            (1, &[note(24, 0, 5)]),
            (2, &[note(0, 0, 0)]),
            (3, &[note(36, 0, 5)]),
        ],
        &[
            [Some(0), None, None, Some(1)],
            [Some(0), None, None, Some(2)],
            [Some(0), None, None, Some(1)],
            [Some(0), None, None, Some(3)],
        ],
    )
}

#[test]
fn each_phrase_with_notes_on_track_4_is_one_loss_and_the_export_still_writes() {
    let app = exported_in_app(playing_on_track_4());

    assert!(
        status_line(&app).starts_with("! EXPORTED TO MUSIC.SNG: 2 LOSSES."),
        "{}",
        status_line(&app)
    );
    assert_eq!(
        log_items(&app),
        [
            "PHRASE 01 ON T4 IS NOT HEARD ENTER GO TO PHRASE",
            "PHRASE 03 ON T4 IS NOT HEARD ENTER GO TO PHRASE",
        ]
    );
}

#[test]
fn track_4_is_left_out_of_the_voices() {
    let song = exported_song(playing_on_track_4());

    let heard: Vec<u8> = (0..3)
        .flat_map(|voice| song.voice_patterns(0, voice))
        .flatten()
        .map(|row| row.note)
        .filter(|note| (0x60..=0xBC).contains(note))
        .collect();
    assert_eq!(heard, [0x84; 4]);
}

#[test]
fn enter_on_a_track_4_loss_opens_its_phrase() {
    let mut app = exported_in_app(playing_on_track_4());
    app.apply(Action::FocusNext);
    app.apply(Action::Move(Direction::Down));

    app.apply(Action::Confirm);

    assert_eq!(app.key_context(), KeyContext::PhrasePitch);
    assert!(pane_text(&app, layout::PHRASE, 0).starts_with("PHRASE 03"));
}

#[test]
fn a_song_heard_on_tracks_1_to_3_reports_no_loss() {
    let app = exported_in_app(project_playing(
        &[(0, &[note(12, 0, 5)]), (1, &[note(0, 0, 0)])],
        &[[Some(0), Some(0), Some(0), Some(1)]],
    ));

    assert!(status_line(&app).starts_with("EXPORTED TO MUSIC.SNG."));
    assert!(log_items(&app).is_empty());
}
