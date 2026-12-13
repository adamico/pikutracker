mod c64_support;
mod picotron_support;
mod support;

use c64_support::{GoatInstrument, GoatSong, exported_in_app, exported_song, log_items};
use picotron_support::{note, project_playing};
use pikutracker_core::app::{Action, Direction, KeyContext, layout};
use pikutracker_core::project::{PhraseId, Project, Step};
use support::{pane_text, status_line};

const TABLE_JUMP: u8 = 0xFF;
const STOP: [(u8, u8); 1] = [(TABLE_JUMP, 0x00)];

fn one_phrase(steps: &[Step]) -> Project {
    let mut project = project_playing(&[(0, steps)], &[[Some(0), None, None, None]]);
    project
        .phrase_mut(PhraseId::new(0))
        .set_length(steps.len() as i32);
    project
}

fn played_on(instrument: u8) -> (GoatSong, GoatInstrument) {
    let song = exported_song(one_phrase(&[note(24, instrument, 7)]));
    let played = song.voice_patterns(0, 0)[0][0].instrument;
    let goat_instrument = song.instruments[usize::from(played) - 1].clone();
    (song, goat_instrument)
}

fn rows_from(rows: &[(u8, u8)], pointer: u8) -> Vec<(u8, u8)> {
    if pointer == 0 {
        return Vec::new();
    }
    let start = usize::from(pointer) - 1;
    let end = rows[start..]
        .iter()
        .position(|(left, _)| *left == TABLE_JUMP)
        .map_or(rows.len(), |jump| start + jump + 1);
    rows[start..end]
        .iter()
        .map(|&(left, right)| match (left, right) {
            (TABLE_JUMP, 0) => (left, 0),
            (TABLE_JUMP, target) => (left, target + 1 - pointer),
            row => row,
        })
        .collect()
}

type WaveAndPulse = (Vec<(u8, u8)>, Vec<(u8, u8)>);

fn tables_of(song: &GoatSong, played: &GoatInstrument) -> WaveAndPulse {
    (
        rows_from(&song.wave_table.rows, played.wave_pointer),
        rows_from(&song.pulse_table.rows, played.pulse_pointer),
    )
}

fn wave_and_pulse(instrument: u8) -> WaveAndPulse {
    let (song, played) = played_on(instrument);
    tables_of(&song, &played)
}

fn waveform(register: u8) -> Vec<(u8, u8)> {
    [(register, 0x00)].into_iter().chain(STOP).collect()
}

const TRIANGLE: u8 = 0x11;
const SAW: u8 = 0x21;
const PULSE: u8 = 0x41;
const NOISE: u8 = 0x81;

#[test]
fn triangle_plays_on_the_sid_triangle() {
    assert_eq!(wave_and_pulse(0), (waveform(TRIANGLE), vec![]));
}

#[test]
fn tilted_saw_plays_on_the_sid_saw() {
    assert_eq!(wave_and_pulse(1), (waveform(SAW), vec![]));
}

#[test]
fn saw_plays_on_the_sid_saw() {
    assert_eq!(wave_and_pulse(2), (waveform(SAW), vec![]));
}

#[test]
fn square_plays_on_the_sid_pulse_at_half_width() {
    assert_eq!(
        wave_and_pulse(3),
        (waveform(PULSE), vec![(0x88, 0x00), (TABLE_JUMP, 0x00)])
    );
}

#[test]
fn pulse_plays_on_the_sid_pulse_at_pico_8_width_of_5_sixteenths() {
    assert_eq!(
        wave_and_pulse(4),
        (waveform(PULSE), vec![(0x85, 0x00), (TABLE_JUMP, 0x00)])
    );
}

#[test]
fn organ_plays_on_the_sid_triangle() {
    assert_eq!(wave_and_pulse(5), (waveform(TRIANGLE), vec![]));
}

#[test]
fn noise_plays_on_the_sid_noise() {
    assert_eq!(wave_and_pulse(6), (waveform(NOISE), vec![]));
}

#[test]
fn phaser_plays_on_the_sid_pulse_sweeping_its_width_down_and_up_every_64_ticks() {
    assert_eq!(
        wave_and_pulse(7),
        (
            waveform(PULSE),
            vec![(0x88, 0x00), (0x20, 0xD0), (0x20, 0x30), (TABLE_JUMP, 0x02)]
        )
    );
}

#[test]
fn every_built_in_instrument_in_one_song_keeps_its_own_tables() {
    let steps: Vec<Step> = (0..8)
        .map(|instrument| note(24 + instrument, instrument, 7))
        .collect();
    let song = exported_song(one_phrase(&steps));

    let tables: Vec<WaveAndPulse> = song.voice_patterns(0, 0)[0][..8]
        .iter()
        .map(|row| tables_of(&song, &song.instruments[usize::from(row.instrument) - 1]))
        .collect();
    let expected: Vec<WaveAndPulse> = (0..8).map(wave_and_pulse).collect();
    assert_eq!(tables, expected);
}

fn substituting_in_two_phrases() -> Project {
    let first: [Step; 4] = [
        note(24, 2, 7),
        note(26, 7, 5),
        note(28, 1, 7),
        note(30, 3, 7),
    ];
    let second: [Step; 4] = [
        note(24, 1, 3),
        note(26, 5, 7),
        note(28, 7, 7),
        note(30, 5, 2),
    ];
    let mut project = project_playing(
        &[(0, &first), (1, &second)],
        &[
            [Some(0), None, None, None],
            [Some(1), None, None, None],
            [Some(0), None, None, None],
        ],
    );
    for id in [0, 1] {
        project.phrase_mut(PhraseId::new(id)).set_length(4);
    }
    project
}

#[test]
fn tilted_saw_organ_and_phaser_are_one_loss_each_in_the_order_first_heard() {
    let app = exported_in_app(substituting_in_two_phrases());

    assert!(
        status_line(&app).starts_with("! EXPORTED TO MUSIC.SNG: 3 LOSSES."),
        "{}",
        status_line(&app)
    );
    assert_eq!(
        log_items(&app),
        [
            "INSTRUMENT 7 PHASER PLAYS AS PULSE ENTER GO TO NOTE",
            "INSTRUMENT 1 TILTED SAW PLAYS AS SAW ENTER GO TO NOTE",
            "INSTRUMENT 5 ORGAN PLAYS AS TRIANGLE ENTER GO TO NOTE",
        ]
    );
}

#[test]
fn enter_on_a_substituted_instrument_opens_its_first_note() {
    let mut app = exported_in_app(substituting_in_two_phrases());
    app.apply(Action::FocusNext);
    for _ in 0..3 {
        app.apply(Action::Move(Direction::Down));
    }

    app.apply(Action::Confirm);

    assert_eq!(app.key_context(), KeyContext::PhrasePitch);
    assert!(pane_text(&app, layout::PHRASE, 0).starts_with("PHRASE 01"));
}

#[test]
fn triangle_saw_square_pulse_and_noise_are_no_loss() {
    let steps: Vec<Step> = [0, 2, 3, 4, 6]
        .into_iter()
        .map(|instrument| note(24 + instrument, instrument, 7))
        .collect();

    let app = exported_in_app(one_phrase(&steps));

    assert!(status_line(&app).starts_with("EXPORTED TO MUSIC.SNG."));
}

fn with_filters_on_phrases() -> Project {
    let mut project = project_playing(
        &[
            (0, &[note(24, 0, 7)]),
            (1, &[note(26, 3, 7)]),
            (2, &[note(28, 2, 7)]),
            (3, &[note(30, 2, 7)]),
        ],
        &[
            [None, Some(2), None, None],
            [Some(0), Some(1), None, Some(3)],
            [Some(0), Some(1), Some(2), None],
        ],
    );
    let noiz_and_buzz = project.phrase_mut(PhraseId::new(0)).filters_mut();
    noiz_and_buzz.set_noiz(true);
    noiz_and_buzz.set_buzz(true);
    let all = project.phrase_mut(PhraseId::new(1)).filters_mut();
    all.set_detune(1);
    all.set_reverb(2);
    all.set_dampen(1);
    project
        .phrase_mut(PhraseId::new(3))
        .filters_mut()
        .set_reverb(1);
    project
}

#[test]
fn each_phrase_with_a_filter_set_is_one_loss_naming_its_filters() {
    let app = exported_in_app(with_filters_on_phrases());

    assert!(
        status_line(&app).starts_with("! EXPORTED TO MUSIC.SNG: 3 LOSSES."),
        "{}",
        status_line(&app)
    );
    assert_eq!(
        log_items(&app),
        [
            "PHRASE 03 ON T4 IS NOT HEARD ENTER GO TO PHRASE",
            "PHRASE 00 LOSES NOIZ, BUZZ ENTER GO TO PHRASE",
            "PHRASE 01 LOSES DETUNE, REVERB, DAMPEN ENTER GO TO PHRASE",
        ]
    );
}

#[test]
fn enter_on_a_filter_loss_opens_its_phrase() {
    let mut app = exported_in_app(with_filters_on_phrases());
    app.apply(Action::FocusNext);
    for _ in 0..3 {
        app.apply(Action::Move(Direction::Down));
    }

    app.apply(Action::Confirm);

    assert_eq!(app.key_context(), KeyContext::PhrasePitch);
    assert!(pane_text(&app, layout::PHRASE, 0).starts_with("PHRASE 01"));
}

#[test]
fn the_sid_filter_is_never_used() {
    let song = exported_song(with_filters_on_phrases());

    assert!(song.filter_table.rows.is_empty());
    assert!(
        song.instruments
            .iter()
            .all(|played| played.filter_pointer == 0)
    );
    let filter_commands: Vec<u8> = song
        .patterns
        .concat()
        .iter()
        .map(|row| row.command)
        .filter(|command| (0xA..=0xC).contains(command))
        .collect();
    assert_eq!(filter_commands, Vec::<u8>::new());
}
