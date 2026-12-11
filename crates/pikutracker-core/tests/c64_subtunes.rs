mod c64_support;
mod picotron_support;
mod support;

use c64_support::{KEYOFF, REST, exported_song};
use picotron_support::{mark, note, project_playing};
use pikutracker_core::project::{Project, SongRowMarks};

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
