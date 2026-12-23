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
    ChainId, Claim, CustomInstrument, Filters, InstrumentSound, PhraseId, Project, SfxInstrument,
    SongRowMarks, Step, TargetCart, WaveformInstrument,
};
use support::{HEADER, M8_STYLE, launched, pane_text, status_line};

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
        sound: InstrumentSound::Waveform(WaveformInstrument::default()),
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
fn each_waveform_instrument_becomes_a_triangle_placeholder_named_after_it() {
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
fn notes_on_a_waveform_instrument_play_its_placeholder_slot() {
    let image = music_image(&exported(playing_custom_instruments()), MUSIC_FILE);

    let first = image.track(0);
    assert_eq!(first.rows[0].instrument, 9);
    assert_eq!(first.rows[1].instrument, 0);
    let second = image.track(1);
    assert_eq!(second.rows[0].instrument, 9);
    assert_eq!(second.rows[1].instrument, 11);
}

#[test]
fn each_waveform_instrument_played_is_one_loss_on_the_status_line_and_in_the_log() {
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

fn sfx_named(name: &str, steps: &[Step], speed: u8, filters: Filters) -> Option<CustomInstrument> {
    Some(CustomInstrument {
        name: Some(name.to_owned()),
        sound: InstrumentSound::Sfx(SfxInstrument {
            steps: steps.to_vec(),
            speed,
            filters,
            loop_start: 0,
            loop_end: 0,
        }),
    })
}

fn playing_every_kind_of_custom_instrument() -> Project {
    let steps: Vec<Step> = (8..=0xF)
        .map(|instrument| note(24, instrument, 5))
        .collect();
    let mut project = project_playing(&[(0, &steps)], &[[Some(0), None, None, None]]);
    let square = [note(24, 3, 7), note(31, 3, 4)];
    let mut noiz = Filters::default();
    noiz.set_noiz(true);
    project.set_custom_instrument(8, sfx_named("FUZZ", &square, 4, noiz));
    project.set_custom_instrument(9, sfx_named("BASS", &square, 4, Filters::default()));
    project.set_custom_instrument(
        0xA,
        sfx_named(
            "WOBBLE",
            &[note(24, 3, 7), Step::new(31, 3, 4, 2).unwrap()],
            4,
            Filters::default(),
        ),
    );
    project.set_custom_instrument(
        0xB,
        Some(CustomInstrument {
            name: Some("WAVE".to_owned()),
            sound: InstrumentSound::Waveform(WaveformInstrument::default()),
        }),
    );
    project.set_custom_instrument(0xC, sfx_named("SLOW", &square, 17, Filters::default()));
    project.set_custom_instrument(
        0xD,
        sfx_named("LONG", &[note(24, 3, 7); 17], 4, Filters::default()),
    );
    project.set_custom_instrument(
        0xE,
        sfx_named(
            "MIXED",
            &(0..8).map(|shape| note(24, shape, 7)).collect::<Vec<_>>(),
            4,
            Filters::default(),
        ),
    );
    project.set_custom_instrument(
        0xF,
        sfx_named("SNARE", &[note(24, 6, 7)], 4, Filters::default()),
    );
    project
}

#[test]
fn a_fully_carried_sfx_instrument_logs_nothing_and_a_partly_carried_one_names_what_it_loses() {
    let app = exported_in_app(playing_every_kind_of_custom_instrument());

    assert_eq!(
        log_items(&app),
        [
            "INSTRUMENT 8 FUZZ LOSES NOIZ ENTER GO TO NOTE",
            "INSTRUMENT A WOBBLE LOSES VIBRATO ENTER GO TO NOTE",
            "INSTRUMENT B WAVE IS A TRIANGLE PLACEHOLDER ENTER GO TO NOTE",
            "INSTRUMENT C SLOW LOSES SPEED ENTER GO TO NOTE",
            "INSTRUMENT D LONG LOSES NOTES PAST 16 ENTER GO TO NOTE",
        ]
    );
}

fn every_dropped_part() -> Vec<Step> {
    let mut steps: Vec<Step> = [1, 2, 3, 6, 7]
        .into_iter()
        .map(|effect| Step::new(24, 0, 7, effect).unwrap())
        .collect();
    steps.resize(17, note(24, 0, 7));
    steps
}

fn every_filter() -> Filters {
    let mut filters = Filters::default();
    filters.set_noiz(true);
    filters.set_buzz(true);
    filters.set_detune(1);
    filters.set_reverb(2);
    filters.set_dampen(1);
    filters
}

#[test]
fn one_loss_names_every_part_an_sfx_instrument_loses() {
    let mut project = project_playing(&[(0, &[note(24, 9, 5)])], &[[Some(0), None, None, None]]);
    project.set_custom_instrument(
        9,
        sfx_named("BASS", &every_dropped_part(), 4, every_filter()),
    );

    let app = exported_in_app(project);

    assert!(
        status_line(&app).starts_with("! EXPORTED TO MUSIC.P64: 1 FILE, 1 LOSS."),
        "{}",
        status_line(&app)
    );
    assert_eq!(
        log_items(&app),
        [
            "INSTRUMENT 9 BASS LOSES SLIDE, VIBRATO, DROP, ARP FAST, ARP SLOW, NOIZ, BUZZ, DETUNE, REVERB, DAMPEN, NOTES PAST 16 ENTER GO TO NOTE"
        ]
    );
}

#[test]
fn effects_on_silent_notes_are_not_named() {
    let steps = [note(24, 0, 7), Step::new(24, 0, 0, 2).unwrap()];
    let mut project = project_playing(&[(0, &[note(24, 9, 5)])], &[[Some(0), None, None, None]]);
    project.set_custom_instrument(9, sfx_named("BASS", &steps, 4, Filters::default()));

    let app = exported_in_app(project);

    assert!(log_items(&app).is_empty(), "{:?}", log_items(&app));
}

#[test]
fn an_sfx_instrument_with_no_audible_note_is_carried_and_logs_nothing() {
    let mut project = project_playing(&[(0, &[note(24, 9, 5)])], &[[Some(0), None, None, None]]);
    project.set_custom_instrument(
        9,
        Some(CustomInstrument {
            name: Some("QUIET".to_owned()),
            ..CustomInstrument::default()
        }),
    );

    let app = exported_in_app(project);

    assert!(log_items(&app).is_empty(), "{:?}", log_items(&app));
}

#[test]
fn enter_on_an_sfx_instrument_loss_opens_its_first_audible_step() {
    let mut project = project_playing(
        &[
            (0, &[note(12, 0, 5), note(12, 11, 0)]),
            (1, &[note(19, 9, 4), note(21, 11, 6)]),
        ],
        &[[Some(0), Some(1), None, None]],
    );
    let vibrato = [Step::new(24, 0, 7, 2).unwrap()];
    project.set_custom_instrument(9, sfx_named("BASS", &vibrato, 4, Filters::default()));
    project.set_custom_instrument(11, sfx_named("LEAD", &vibrato, 4, Filters::default()));
    let mut app = exported_in_app(project);
    assert_eq!(
        log_items(&app),
        [
            "INSTRUMENT 9 BASS LOSES VIBRATO ENTER GO TO NOTE",
            "INSTRUMENT B LEAD LOSES VIBRATO ENTER GO TO NOTE",
        ]
    );
    app.apply(Action::FocusNext);
    app.apply(Action::Move(Direction::Down));

    app.apply(Action::Confirm);

    assert_eq!(app.key_context(), KeyContext::PhrasePitch);
    assert!(pane_text(&app, layout::PHRASE, 0).starts_with("PHRASE 01"));
}

#[test]
fn a_rebuilt_sfx_instrument_carries_its_name_and_plays_its_slot_beside_a_waveform_placeholder() {
    let image = music_image(
        &exported(playing_every_kind_of_custom_instrument()),
        MUSIC_FILE,
    );

    let triangle = image.instrument(0);
    let mut rebuilt = image.instrument(9);
    assert_eq!(rebuilt.name(), "BASS");
    rebuilt.set_name(&triangle.name());
    assert_ne!(rebuilt, triangle);
    assert_eq!(image.track(0).rows[1].instrument, 9);
    let mut waveform = image.instrument(0xB);
    assert_eq!(waveform.name(), "WAVE");
    waveform.set_name(&triangle.name());
    assert_eq!(waveform, triangle);
}

fn playing_bass(steps: &[Step], loop_end: u8) -> Project {
    let mut project = project_playing(&[(0, &[note(24, 9, 5)])], &[[Some(0), None, None, None]]);
    project.set_custom_instrument(
        9,
        Some(CustomInstrument {
            name: Some("BASS".to_owned()),
            sound: InstrumentSound::Sfx(SfxInstrument {
                steps: steps.to_vec(),
                speed: 8,
                filters: Filters::default(),
                loop_start: 0,
                loop_end,
            }),
        }),
    );
    project
}

#[test]
fn an_sfx_instrument_with_fades_and_no_other_dropped_part_logs_no_loss() {
    let fades = [
        Step::new(24, 0, 7, 4).unwrap(),
        Step::new(24, 0, 7, 5).unwrap(),
    ];

    let app = exported_in_app(playing_bass(&fades, 2));

    assert!(log_items(&app).is_empty(), "{:?}", log_items(&app));
}

#[test]
fn an_sfx_instrument_whose_fade_in_follows_an_audible_note_loses_its_fade_in() {
    let fades = [note(24, 0, 2), Step::new(24, 0, 1, 4).unwrap()];

    let app = exported_in_app(playing_bass(&fades, 0));

    assert_eq!(
        log_items(&app),
        ["INSTRUMENT 9 BASS LOSES FADE IN ENTER GO TO NOTE"]
    );
}

#[test]
fn an_sfx_instrument_whose_fade_out_comes_before_an_audible_note_loses_its_fade_out() {
    let fades = [Step::new(24, 0, 7, 5).unwrap(), note(24, 0, 2)];

    let app = exported_in_app(playing_bass(&fades, 0));

    assert_eq!(
        log_items(&app),
        ["INSTRUMENT 9 BASS LOSES FADE OUT ENTER GO TO NOTE"]
    );
}

fn fades_then_plain_until(notes: usize, last_effect: u8) -> Vec<Step> {
    let mut steps = vec![
        Step::new(24, 0, 7, 4).unwrap(),
        Step::new(24, 0, 7, 5).unwrap(),
        note(24, 0, 0),
    ];
    steps.resize(notes, note(24, 0, 7));
    steps[15] = Step::new(24, 0, 7, last_effect).unwrap();
    steps
}

#[test]
fn fades_whose_16th_note_glides_to_silence_lose_only_note_16_fades() {
    for (notes, expected) in [
        (16, "INSTRUMENT 9 BASS LOSES NOTE 16 FADES ENTER GO TO NOTE"),
        (
            17,
            "INSTRUMENT 9 BASS LOSES NOTE 16 FADES, NOTES PAST 16 ENTER GO TO NOTE",
        ),
    ] {
        let app = exported_in_app(playing_bass(&fades_then_plain_until(notes, 0), 0));

        assert_eq!(log_items(&app), [expected]);
    }
}

#[test]
fn fades_whose_16th_note_fades_out_lose_nothing_for_it() {
    let app = exported_in_app(playing_bass(&fades_then_plain_until(16, 5), 0));
    assert!(log_items(&app).is_empty(), "{:?}", log_items(&app));

    let app = exported_in_app(playing_bass(&fades_then_plain_until(17, 5), 0));
    assert_eq!(
        log_items(&app),
        ["INSTRUMENT 9 BASS LOSES NOTES PAST 16 ENTER GO TO NOTE"]
    );
}

#[test]
fn note_16_fades_is_named_after_the_fades_and_before_the_arpeggios() {
    let mut steps = fades_then_plain_until(16, 0);
    steps[4] = Step::new(24, 0, 7, 4).unwrap();
    steps[5] = Step::new(24, 0, 7, 6).unwrap();

    let app = exported_in_app(playing_bass(&steps, 0));

    assert_eq!(
        log_items(&app),
        ["INSTRUMENT 9 BASS LOSES FADE IN, NOTE 16 FADES, ARP FAST ENTER GO TO NOTE"]
    );
}

#[test]
fn every_dropped_effect_is_named_in_effect_order() {
    let steps: Vec<Step> = [7, 5, 1, 4, 0, 3, 6, 2]
        .into_iter()
        .map(|effect| Step::new(24, 0, 7, effect).unwrap())
        .collect();

    let app = exported_in_app(playing_bass(&steps, 0));

    assert_eq!(
        log_items(&app),
        [
            "INSTRUMENT 9 BASS LOSES SLIDE, VIBRATO, DROP, FADE IN, FADE OUT, ARP FAST, ARP SLOW ENTER GO TO NOTE"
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
fn enter_on_a_waveform_instrument_loss_opens_its_first_note() {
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

fn pico8_export_log(project: Project) -> Vec<String> {
    let mut app = App::with_project(project);
    app.apply(Action::Pico8Export);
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
fn a_refused_picotron_export_writes_nothing_and_logs_what_pico8_export_logs() {
    let expected = pico8_export_log(refused_both_ways());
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

fn claiming_8_slots(mut project: Project) -> Project {
    project.set_target_cart(Some(TargetCart {
        path: "game.p8".to_owned(),
        claim: Claim {
            sfx: (0..8).collect(),
            first_and_last_pattern: Some((0, 7)),
        },
        claimed_bytes_hash: None,
    }));
    project
}

fn joined(lines: &[String]) -> String {
    lines
        .iter()
        .map(|line| line.trim())
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn shows_the_song_is_too_big_for_a_cart(app: &mut App) {
    let requests = picotron_export_requests(app, &new_picotron_cart());

    assert_eq!(requests, []);
    assert!(
        status_line(app).contains("EXPORT FAILED: 2 PROBLEMS"),
        "{}",
        status_line(app)
    );
    let shown = joined(&log_lines(app));
    assert!(
        shown.starts_with(
            "ERR THE SONG NEEDS 65 SFX, A CART HOLDS 64 ERR THE SONG NEEDS 65 PATTERNS, A CART HOLDS 64"
        ),
        "{shown}"
    );
    assert!(!shown.contains("THE CLAIM HAS"), "{shown}");
    assert!(!shown.contains("EDIT CLAIM"), "{shown}");
}

#[test]
fn a_song_too_big_for_a_cart_is_refused_though_each_tune_fits() {
    let mut app = with_target(two_tunes_needing_65_sfx_and_patterns(), CART_NAME);

    shows_the_song_is_too_big_for_a_cart(&mut app);
}

#[test]
fn a_song_too_big_for_a_cart_has_no_edit_claim_hint_in_m8_style() {
    let mut app = launched(
        with_target(two_tunes_needing_65_sfx_and_patterns(), CART_NAME),
        M8_STYLE,
    );

    shows_the_song_is_too_big_for_a_cart(&mut app);
}

#[test]
fn pico8_export_still_names_the_claim_for_a_song_too_big_for_it() {
    let project = claiming_8_slots(two_tunes_needing_65_sfx_and_patterns());

    let log = joined(&pico8_export_log(project));

    assert!(log.contains("NEEDS 65 SFX, THE CLAIM HAS 8"), "{log}");
    assert!(log.contains("NEEDS 65 PATTERNS, THE CLAIM HAS 8"), "{log}");
    assert!(log.contains("EDIT CLAIM"), "{log}");
}

#[test]
fn an_exact_speed_above_16_logs_nothing() {
    for speed in [20, 48, 112, 176] {
        let mut project = playing_bass(&[note(24, 0, 7)], 0);
        project.set_custom_instrument(
            9,
            sfx_named("BASS", &[note(24, 0, 7)], speed, Filters::default()),
        );

        let app = exported_in_app(project);

        assert!(log_items(&app).is_empty(), "{speed}: {:?}", log_items(&app));
    }
}

#[test]
fn speed_is_named_after_the_filters_and_before_the_notes_past_16() {
    let mut noiz = Filters::default();
    noiz.set_noiz(true);
    let mut project = project_playing(&[(0, &[note(24, 9, 5)])], &[[Some(0), None, None, None]]);
    project.set_custom_instrument(9, sfx_named("BASS", &[note(24, 0, 7); 17], 201, noiz));

    let app = exported_in_app(project);

    assert_eq!(
        log_items(&app),
        ["INSTRUMENT 9 BASS LOSES NOIZ, SPEED, NOTES PAST 16 ENTER GO TO NOTE"]
    );
}

const BASS: u8 = 9;
const TRIANGLE: u8 = 0;

fn bass(pitch: u8) -> Step {
    note(pitch, BASS, 5)
}

fn bass_dropping(pitch: u8) -> Step {
    Step::new(pitch, BASS, 5, 3).unwrap()
}

fn playing_plain_bass(phrases: &[(u8, &[Step])], song: &[[Option<u8>; 4]]) -> Project {
    let mut project = project_playing(phrases, song);
    for &(id, steps) in phrases {
        project
            .phrase_mut(PhraseId::new(id))
            .set_length(steps.len() as i32);
    }
    project.set_custom_instrument(
        BASS,
        sfx_named("BASS", &[note(24, 0, 7)], 8, Filters::default()),
    );
    project
}

const LOSES_RESTART: &str = "INSTRUMENT 9 BASS LOSES RESTART ENTER GO TO NOTE";

#[test]
fn a_note_held_into_the_next_chain_row_on_a_rebuilt_instrument_loses_restart() {
    let held = [bass(24), bass(24)];
    let project = playing_plain_bass(
        &[(0, &held)],
        &[[Some(0), None, None, None], [Some(0), None, None, None]],
    );

    let app = exported_in_app(project);

    assert_eq!(log_items(&app), [LOSES_RESTART]);
}

#[test]
fn restart_is_named_after_note_16_fades() {
    let held = [bass(24), bass(24)];
    let mut project = playing_plain_bass(
        &[(0, &held)],
        &[[Some(0), None, None, None], [Some(0), None, None, None]],
    );
    project.set_custom_instrument(
        BASS,
        sfx_named(
            "BASS",
            &fades_then_plain_until(16, 0),
            8,
            Filters::default(),
        ),
    );

    let app = exported_in_app(project);

    assert_eq!(
        log_items(&app),
        ["INSTRUMENT 9 BASS LOSES NOTE 16 FADES, RESTART ENTER GO TO NOTE"]
    );
}

#[test]
fn a_new_pitch_or_the_end_of_the_tune_after_a_chain_row_loses_nothing() {
    let project = playing_plain_bass(
        &[(0, &[bass(24), bass(24)]), (1, &[bass(26), bass(24)])],
        &[[Some(0), None, None, None], [Some(1), None, None, None]],
    );

    let app = exported_in_app(project);

    assert!(log_items(&app).is_empty(), "{:?}", log_items(&app));
}

#[test]
fn a_note_held_across_a_loop_back_loses_restart() {
    let held = [bass(24), bass(24)];
    let mut project = playing_plain_bass(&[(0, &held)], &[[Some(0), None, None, None]]);
    project.set_song_row_marks(
        0,
        SongRowMarks {
            loop_back: true,
            ..SongRowMarks::default()
        },
    );

    let app = exported_in_app(project);

    assert_eq!(log_items(&app), [LOSES_RESTART]);
}

fn looping_bass_beside_a_triangle_of(
    looped: &[Step],
    loop_start: i32,
    triangle_steps: usize,
    song_rows: usize,
) -> Project {
    let triangle = vec![note(24, TRIANGLE, 5); triangle_steps];
    let mut project = playing_plain_bass(
        &[(0, looped), (1, &triangle)],
        &vec![[Some(0), Some(1), None, None]; song_rows],
    );
    project
        .phrase_mut(PhraseId::new(0))
        .set_loop(loop_start, looped.len() as i32);
    project
}

#[test]
fn a_looping_track_ending_its_chain_row_mid_loop_loses_restart_only_where_it_ends_on_the_next_rows_note()
 {
    let looped = [bass(24), bass(26)];
    for (triangle_steps, expected) in [(3, vec![LOSES_RESTART]), (4, vec![])] {
        let project = looping_bass_beside_a_triangle_of(&looped, 0, triangle_steps, 2);

        let app = exported_in_app(project);

        assert_eq!(log_items(&app), expected, "{triangle_steps}");
    }
}

#[test]
fn a_loop_held_on_one_note_loses_restart_only_when_it_comes_round() {
    for (triangle_steps, expected) in [(6, vec![LOSES_RESTART]), (4, vec![])] {
        let project = looping_bass_beside_a_triangle_of(&[bass(24); 4], 0, triangle_steps, 1);

        let app = exported_in_app(project);

        assert_eq!(log_items(&app), expected, "{triangle_steps}");
    }
}

#[test]
fn a_drop_at_a_new_pitch_on_a_loops_first_row_loses_restart_when_it_comes_round() {
    let looped = [bass(24), bass_dropping(26), bass(26)];

    let app = exported_in_app(looping_bass_beside_a_triangle_of(&looped, 1, 5, 1));

    assert_eq!(log_items(&app), [LOSES_RESTART]);
}

#[test]
fn a_loop_its_rows_restart_as_it_comes_round_loses_nothing() {
    let looped = [bass(24), bass(26), bass(24), bass(24)];

    let app = exported_in_app(looping_bass_beside_a_triangle_of(&looped, 0, 6, 1));

    assert!(log_items(&app).is_empty(), "{:?}", log_items(&app));
}

#[test]
fn restart_is_named_after_the_effects_and_before_the_filters() {
    let held = [bass(24), bass(24)];
    let mut project = playing_plain_bass(
        &[(0, &held)],
        &[[Some(0), None, None, None], [Some(0), None, None, None]],
    );
    let mut noiz = Filters::default();
    noiz.set_noiz(true);
    project.set_custom_instrument(
        BASS,
        sfx_named("BASS", &[Step::new(24, 0, 7, 2).unwrap()], 8, noiz),
    );

    let app = exported_in_app(project);

    assert_eq!(
        log_items(&app),
        ["INSTRUMENT 9 BASS LOSES VIBRATO, RESTART, NOIZ ENTER GO TO NOTE"]
    );
}

#[test]
fn restart_lost_in_a_later_tune_joins_the_instruments_one_loss() {
    let held = [bass(24), bass(24)];
    let mut project = playing_plain_bass(
        &[(0, &held)],
        &[
            [Some(0), None, None, None],
            [Some(0), None, None, None],
            [Some(0), None, None, None],
        ],
    );
    project.set_song_row_marks(
        0,
        SongRowMarks {
            stop: true,
            ..SongRowMarks::default()
        },
    );
    project.set_custom_instrument(
        BASS,
        sfx_named(
            "BASS",
            &[Step::new(24, 0, 7, 2).unwrap()],
            8,
            Filters::default(),
        ),
    );

    let app = exported_in_app(project);

    assert_eq!(
        log_items(&app),
        ["INSTRUMENT 9 BASS LOSES VIBRATO, RESTART ENTER GO TO NOTE"]
    );
}
