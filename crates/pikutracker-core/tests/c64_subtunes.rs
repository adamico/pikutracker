mod c64_support;
mod picotron_support;
mod support;

use c64_support::{
    KEYOFF, REST, SONG_NAME, TEMPO, THIS_VOICE_ONLY, VOICES, c64_export_requests, exported_in_app,
    exported_song, log_items, row, with_c64_target,
};
use picotron_support::{mark, note, project_playing};
use pikutracker_core::app::App;
use pikutracker_core::project::{PhraseId, Project, SongRowMarks};
use support::status_line;

fn refused(project: Project) -> App {
    let mut app = with_c64_target(project, SONG_NAME);
    assert_eq!(c64_export_requests(&mut app), []);
    assert!(
        status_line(&app).contains("EXPORT FAILED: 1 PROBLEM"),
        "{}",
        status_line(&app)
    );
    app
}

#[test]
fn more_than_32_tunes_are_refused_and_nothing_is_written() {
    let rows: Vec<[Option<u8>; 4]> = (0..33).map(|_| [Some(0), None, None, None]).collect();
    let mut project = project_playing(&[(0, &[note(12, 0, 5)])], &rows);
    for row in 0..33 {
        mark(&mut project, row, STOP);
    }

    let app = refused(project);

    assert_eq!(
        log_items(&app),
        ["THE SONG HAS 33 TUNES, GOATTRACKER HOLDS 32 SUBTUNES ENTER GO TO SONG"]
    );
}

#[test]
fn a_chain_row_needing_more_than_128_rows_on_a_voice_is_refused() {
    let mut project = project_playing(
        &[
            (0, &[note(12, 0, 5)]),
            (1, &[note(24, 0, 5), note(26, 0, 5)]),
        ],
        &[[Some(0), Some(1), None, None]],
    );
    set_phrase(&mut project, 0, 3, 32);
    set_phrase(&mut project, 1, 255, 2);

    let app = refused(project);

    assert_eq!(
        log_items(&app),
        ["PHRASE 00 ON T1 NEEDS 170 ROWS, A GOATTRACKER PATTERN HOLDS 128 ENTER GO TO PHRASE"]
    );
}

fn at_speeds_1_and_2() -> Project {
    let mut project = project_playing(
        &[
            (
                0,
                &[
                    note(0, 0, 5),
                    note(1, 0, 5),
                    note(2, 0, 5),
                    note(3, 0, 5),
                    note(4, 0, 5),
                    note(5, 0, 5),
                ],
            ),
            (1, &[note(12, 0, 5), note(13, 0, 5), note(14, 0, 5)]),
        ],
        &[[Some(0), Some(1), None, None], [Some(1), None, None, None]],
    );
    set_phrase(&mut project, 0, 1, 6);
    set_phrase(&mut project, 1, 2, 3);
    mark(&mut project, 1, LOOP_BACK);
    project
}

#[test]
fn a_phrase_at_speed_1_or_2_plays_a_step_every_3_ticks_in_lockstep() {
    let song = exported_song(at_speeds_1_and_2());

    assert_eq!(
        song.voice_patterns(0, 0)[0],
        [row(0x78, 1, TEMPO, THIS_VOICE_ONLY | 3), row(0x7B, 1, 0, 0)]
    );
    assert_eq!(
        song.voice_patterns(0, 1)[0],
        [row(0x84, 1, TEMPO, THIS_VOICE_ONLY | 3), row(0x85, 1, 0, 0)]
    );
    assert_eq!(step_ticks(&song, 0, 2), [6, 6]);
}

#[test]
fn each_phrase_at_speed_1_or_2_is_one_loss_for_the_steps_between_every_3_ticks() {
    let app = exported_in_app(at_speeds_1_and_2());

    assert!(
        status_line(&app).starts_with("! EXPORTED TO MUSIC.SNG: 2 LOSSES."),
        "{}",
        status_line(&app)
    );
    assert_eq!(
        log_items(&app),
        [
            "PHRASE 00 AT SPEED 1 PLAYS ONE STEP EVERY 3 TICKS ENTER GO TO PHRASE",
            "PHRASE 01 AT SPEED 2 PLAYS ONE STEP EVERY 3 TICKS ENTER GO TO PHRASE",
        ]
    );
}

fn three_rows_of_one_note() -> Project {
    project_playing(
        &[
            (0, &[note(12, 0, 5)]),
            (1, &[note(14, 0, 5)]),
            (2, &[note(16, 0, 5)]),
            (3, &[note(18, 0, 5)]),
        ],
        &[
            [Some(0), None, None, None],
            [Some(1), None, None, None],
            [Some(2), None, None, None],
            [Some(3), None, None, None],
        ],
    )
}

fn restarts(song: &c64_support::GoatSong, subtune: usize) -> Vec<u8> {
    song.subtunes[subtune]
        .iter()
        .map(|orderlist| orderlist.restart)
        .collect()
}

const LOOP_START: SongRowMarks = SongRowMarks {
    loop_start: true,
    loop_back: false,
    stop: false,
};
const LOOP_BACK: SongRowMarks = SongRowMarks {
    loop_start: false,
    loop_back: true,
    stop: false,
};
const STOP: SongRowMarks = SongRowMarks {
    loop_start: false,
    loop_back: false,
    stop: true,
};

#[test]
fn each_tune_is_one_subtune_in_song_order() {
    let mut project = project_playing(
        &[
            (0, &[note(12, 0, 5)]),
            (1, &[note(14, 0, 5)]),
            (2, &[note(16, 0, 5)]),
        ],
        &[
            [Some(0), None, None, None],
            [Some(1), None, None, None],
            [None, None, None, None],
            [Some(2), None, None, None],
        ],
    );
    mark(&mut project, 0, STOP);

    let song = exported_song(project);

    let first_notes: Vec<u8> = (0..song.subtunes.len())
        .map(|subtune| song.voice_patterns(subtune, 0)[0][0].note)
        .collect();
    assert_eq!(first_notes, [0x84, 0x86, 0x88]);
}

#[test]
fn a_loop_back_restarts_its_subtune_at_the_step_of_its_loop_start() {
    let mut project = three_rows_of_one_note();
    mark(&mut project, 0, STOP);
    mark(&mut project, 2, LOOP_START);
    mark(&mut project, 3, LOOP_BACK);

    let song = exported_song(project);

    assert_eq!(song.subtunes.len(), 2);
    assert_eq!(song.subtunes[1][0].entries.len(), 3);
    assert_eq!(restarts(&song, 1), [1, 1, 1]);
}

#[test]
fn a_loop_back_without_a_loop_start_restarts_at_the_tunes_first_row() {
    let mut project = three_rows_of_one_note();
    mark(&mut project, 3, LOOP_BACK);

    let song = exported_song(project);

    assert_eq!(song.subtunes[0][0].entries.len(), 4);
    assert_eq!(restarts(&song, 0), [0, 0, 0]);
}

fn ends_in_a_silence_that_holds(song: &c64_support::GoatSong, subtune: usize, steps: usize) {
    for orderlist in &song.subtunes[subtune] {
        assert_eq!(orderlist.entries.len(), steps + 1);
        assert_eq!(usize::from(orderlist.restart), steps);
        let silence = &song.patterns[usize::from(orderlist.entries[steps])];
        assert!(silence[0].note == KEYOFF);
        assert!(silence[1..].iter().all(|row| row.note == REST));
    }
}

#[test]
fn a_stop_ends_its_subtune_in_a_silence_that_holds() {
    let mut project = three_rows_of_one_note();
    mark(&mut project, 1, STOP);

    let song = exported_song(project);

    ends_in_a_silence_that_holds(&song, 0, 2);
}

#[test]
fn a_tune_ending_at_the_end_of_the_song_ends_in_silence_too() {
    let song = exported_song(three_rows_of_one_note());

    ends_in_a_silence_that_holds(&song, 0, 4);
}

fn step_ticks(song: &c64_support::GoatSong, subtune: usize, voice: usize) -> Vec<u32> {
    let mut tempo = 0;
    song.voice_patterns(subtune, voice)
        .iter()
        .map(|rows| {
            rows.iter()
                .map(|row| {
                    if row.command == TEMPO {
                        assert!(row.data & THIS_VOICE_ONLY != 0, "a tempo for every voice");
                        tempo = u32::from(row.data & !THIS_VOICE_ONLY);
                    }
                    tempo
                })
                .sum()
        })
        .collect()
}

fn set_phrase(project: &mut Project, id: u8, speed: i32, length: i32) {
    let phrase = project.phrase_mut(PhraseId::new(id));
    phrase.set_speed(speed);
    phrase.set_length(length);
}

#[test]
fn phrases_at_different_speeds_keep_their_own_tempo_and_their_chain_row_in_lockstep() {
    let mut project = project_playing(
        &[
            (0, &[note(12, 0, 5), note(14, 0, 5), note(16, 0, 5)]),
            (1, &[note(24, 0, 5), note(26, 0, 5)]),
        ],
        &[[Some(0), Some(1), None, None]],
    );
    set_phrase(&mut project, 0, 4, 3);
    set_phrase(&mut project, 1, 5, 2);
    mark(&mut project, 0, LOOP_BACK);

    let song = exported_song(project);

    let ticks: Vec<Vec<u32>> = (0..VOICES)
        .map(|voice| step_ticks(&song, 0, voice))
        .collect();
    assert_eq!(ticks, [[12], [12], [12]]);
    assert_eq!(
        song.voice_patterns(0, 0)[0],
        [
            row(0x84, 1, TEMPO, THIS_VOICE_ONLY | 4),
            row(0x86, 1, 0, 0),
            row(0x88, 1, 0, 0),
        ]
    );
    assert_eq!(
        song.voice_patterns(0, 1)[0],
        [
            row(0x90, 1, TEMPO, THIS_VOICE_ONLY | 5),
            row(0x92, 1, TEMPO, THIS_VOICE_ONLY | 7),
        ]
    );
}

#[test]
fn a_speed_above_127_holds_each_step_over_rows_of_at_most_127_ticks() {
    let mut project = project_playing(
        &[(0, &[note(12, 0, 5), note(14, 0, 5)])],
        &[[Some(0), None, None, None]],
    );
    set_phrase(&mut project, 0, 200, 2);
    mark(&mut project, 0, LOOP_BACK);

    let song = exported_song(project);

    assert_eq!(
        song.voice_patterns(0, 0)[0],
        [
            row(0x84, 1, TEMPO, THIS_VOICE_ONLY | 127),
            row(REST, 0, TEMPO, THIS_VOICE_ONLY | 73),
            row(0x86, 1, TEMPO, THIS_VOICE_ONLY | 127),
            row(REST, 0, TEMPO, THIS_VOICE_ONLY | 73),
        ]
    );
    assert_eq!(step_ticks(&song, 0, 1), [400]);
}
