mod picotron_support;
mod support;

use picotron_support::{
    CART_NAME, MUSIC_FILE, exported, in_folder, music_image, new_picotron_cart, note,
    picotron_export, picotron_export_requests, project_playing, with_target,
};
use pikutracker_core::app::{
    Action, App, Direction, FileRequest, FileResponse, KeyContext, layout,
};
use pikutracker_core::project::{
    ChainId, Claim, CustomInstrument, PhraseId, Project, SongRowMarks, Step, TargetCart,
};
use support::{HEADER, pane_text, status_line};

fn log_lines(app: &App) -> Vec<String> {
    (1..layout::RIGHT_SLOT.rows)
        .map(|row| pane_text(app, layout::RIGHT_SLOT, row))
        .collect()
}

fn log_items(app: &App) -> Vec<String> {
    let mut items: Vec<String> = Vec::new();
    for line in log_lines(app) {
        let line = line.trim();
        if let Some(text) = line.strip_prefix("WRN ") {
            items.push(text.trim().to_owned());
        } else if let Some(item) = items.last_mut().filter(|_| !line.is_empty()) {
            item.push(' ');
            item.push_str(line);
        }
    }
    items
}

fn exported_in_app(project: Project) -> App {
    let mut app = with_target(project, CART_NAME);
    picotron_export(&mut app, &new_picotron_cart());
    app
}

fn named(name: &str) -> Option<CustomInstrument> {
    Some(CustomInstrument {
        name: Some(name.to_owned()),
        ..CustomInstrument::default()
    })
}

fn playing_custom_instruments() -> Project {
    let mut project = project_playing(
        &[
            (0, &[note(12, 9, 5), note(14, 0, 5)]),
            (1, &[note(19, 9, 4), note(21, 11, 6)]),
        ],
        &[[Some(0), Some(1), None, None]],
    );
    project.set_custom_instrument(9, named("BASS"));
    project.set_custom_instrument(11, named("LEAD"));
    project
}

#[test]
fn each_custom_instrument_becomes_a_triangle_placeholder_named_after_it() {
    let image = music_image(&exported(playing_custom_instruments()), MUSIC_FILE);

    let triangle = image.instrument(0);
    for (slot, name) in [(9, "BASS"), (11, "LEAD")] {
        let mut placeholder = image.instrument(slot);
        assert_eq!(placeholder.name(), name);
        placeholder.set_name(&triangle.name());
        assert_eq!(placeholder, triangle, "slot {slot}");
    }
}

#[test]
fn notes_on_a_custom_instrument_play_its_placeholder_slot() {
    let image = music_image(&exported(playing_custom_instruments()), MUSIC_FILE);

    let first = image.track(0);
    assert_eq!(first.rows[0].instrument, 9);
    assert_eq!(first.rows[1].instrument, 0);
    let second = image.track(1);
    assert_eq!(second.rows[0].instrument, 9);
    assert_eq!(second.rows[1].instrument, 11);
}

#[test]
fn each_custom_instrument_played_is_one_loss_on_the_status_line_and_in_the_log() {
    let app = exported_in_app(playing_custom_instruments());

    assert!(
        status_line(&app).starts_with("! EXPORTED TO MUSIC.P64: 1 FILE, 2 LOSSES."),
        "{}",
        status_line(&app)
    );
    assert_eq!(
        log_items(&app),
        [
            "INSTRUMENT 9 BASS IS A TRIANGLE PLACEHOLDER ENTER GO TO NOTE",
            "INSTRUMENT B LEAD IS A TRIANGLE PLACEHOLDER ENTER GO TO NOTE",
        ]
    );
}

fn playing_filters() -> Project {
    let mut project = project_playing(
        &[
            (0, &[note(12, 0, 5)]),
            (1, &[note(14, 1, 5)]),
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

#[test]
fn each_phrase_with_filters_is_one_loss_naming_them() {
    let app = exported_in_app(playing_filters());

    assert!(
        status_line(&app).starts_with("! EXPORTED TO MUSIC.P64: 1 FILE, 2 LOSSES."),
        "{}",
        status_line(&app)
    );
    assert_eq!(
        log_items(&app),
        [
            "PHRASE 00 LOSES NOIZ, REVERB ENTER GO TO PHRASE",
            "PHRASE 01 LOSES BUZZ, DETUNE, DAMPEN ENTER GO TO PHRASE",
        ]
    );
}

#[test]
fn enter_on_a_filter_loss_opens_its_phrase() {
    let mut app = exported_in_app(playing_filters());
    app.apply(Action::FocusNext);
    app.apply(Action::Move(Direction::Down));

    app.apply(Action::Confirm);

    assert_eq!(app.key_context(), KeyContext::PhrasePitch);
    assert!(pane_text(&app, layout::PHRASE, 0).starts_with("PHRASE 01"));
}

#[test]
fn enter_on_a_custom_instrument_loss_opens_its_first_note() {
    let mut app = exported_in_app(playing_custom_instruments());
    app.apply(Action::FocusNext);
    app.apply(Action::Move(Direction::Down));

    app.apply(Action::Confirm);

    assert_eq!(app.key_context(), KeyContext::PhrasePitch);
    assert!(pane_text(&app, layout::PHRASE, 0).starts_with("PHRASE 01"));
}

fn refused_both_ways() -> Project {
    let mut project = project_playing(
        &[(0, &[note(12, 0, 5)]), (1, &[note(50, 0, 5)])],
        &[[Some(0), Some(1), None, None], [None, None, Some(0), None]],
    );
    project
        .chain_mut(ChainId::new(1))
        .entry_mut(0)
        .as_mut()
        .unwrap()
        .set_transpose(20);
    project.set_target_cart(Some(TargetCart {
        path: "game.p8".to_owned(),
        claim: Claim {
            sfx: (0..16).collect(),
            first_and_last_pattern: Some((0, 15)),
        },
        claimed_bytes_hash: None,
    }));
    project
}

fn cart_export_log(project: Project) -> Vec<String> {
    let mut app = App::with_project(project);
    app.apply(Action::Export);
    let path = in_folder("game.p8");
    assert_eq!(
        app.take_file_requests(),
        [FileRequest::ReadBytes { path: path.clone() }]
    );
    app.receive_file(FileResponse::BytesRead {
        path,
        contents: HEADER.as_bytes().to_vec(),
    });
    assert_eq!(app.take_file_requests(), []);
    log_lines(&app)
}

#[test]
fn a_refused_picotron_export_writes_nothing_and_logs_what_cart_export_logs() {
    let expected = cart_export_log(refused_both_ways());
    let mut app = with_target(refused_both_ways(), CART_NAME);

    let requests = picotron_export_requests(&mut app, &new_picotron_cart());

    assert_eq!(requests, []);
    assert!(
        expected.iter().any(|line| line.contains("PHRASE 01 STEP")),
        "{expected:?}"
    );
    assert_eq!(log_lines(&app), expected);
}

#[test]
fn a_loss_in_several_tunes_is_listed_once_with_instruments_first() {
    let mut project = project_playing(
        &[(0, &[note(12, 0, 5)]), (1, &[note(14, 9, 5)])],
        &[[Some(0), None, None, None], [Some(0), Some(1), None, None]],
    );
    project.set_song_row_marks(
        0,
        SongRowMarks {
            stop: true,
            ..SongRowMarks::default()
        },
    );
    project.set_custom_instrument(9, named("BASS"));
    project
        .phrase_mut(PhraseId::new(0))
        .filters_mut()
        .set_noiz(true);

    let image = music_image(&exported(project.clone()), "sfx/2.sfx");
    let app = exported_in_app(project);

    assert_eq!(image.instrument(9).name(), "BASS");
    assert!(
        status_line(&app).starts_with("! EXPORTED TO MUSIC.P64: 2 FILES, 2 LOSSES."),
        "{}",
        status_line(&app)
    );
    assert_eq!(
        log_items(&app),
        [
            "INSTRUMENT 9 BASS IS A TRIANGLE PLACEHOLDER ENTER GO TO NOTE",
            "PHRASE 00 LOSES NOIZ ENTER GO TO PHRASE",
        ]
    );
}

fn two_tunes_needing_65_sfx_and_patterns() -> Project {
    let steps: Vec<[Step; 1]> = (0..65u8)
        .map(|row| [note(row % 48, 0, 1 + row / 48)])
        .collect();
    let phrases: Vec<(u8, &[Step])> = (0..65u8)
        .zip(&steps)
        .map(|(row, steps)| (row, &steps[..]))
        .collect();
    let song: Vec<[Option<u8>; 4]> = (0..65u8).map(|row| [Some(row), None, None, None]).collect();
    let mut project = project_playing(&phrases, &song);
    project.set_song_row_marks(
        31,
        SongRowMarks {
            stop: true,
            ..SongRowMarks::default()
        },
    );
    project
}

fn claiming_a_whole_cart(mut project: Project) -> Project {
    project.set_target_cart(Some(TargetCart {
        path: "game.p8".to_owned(),
        claim: Claim {
            sfx: (0..64).collect(),
            first_and_last_pattern: Some((0, 63)),
        },
        claimed_bytes_hash: None,
    }));
    project
}

#[test]
fn a_song_too_big_for_a_cart_is_refused_though_each_tune_fits() {
    let project = two_tunes_needing_65_sfx_and_patterns();
    let expected = cart_export_log(claiming_a_whole_cart(project.clone()));
    let mut app = with_target(project, CART_NAME);

    let requests = picotron_export_requests(&mut app, &new_picotron_cart());

    assert_eq!(requests, []);
    assert!(
        status_line(&app).contains("EXPORT FAILED: 2 PROBLEMS"),
        "{}",
        status_line(&app)
    );
    let shown: Vec<String> = log_lines(&app)
        .iter()
        .map(|line| line.trim().to_owned())
        .collect();
    let shown = shown.join(" ");
    assert!(shown.contains("NEEDS 65 SFX, THE CLAIM HAS 64"), "{shown}");
    assert!(
        shown.contains("NEEDS 65 PATTERNS, THE CLAIM HAS 64"),
        "{shown}"
    );
    assert_eq!(log_lines(&app), expected);
}
