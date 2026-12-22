mod nekomata_support;
mod picotron_support;
mod support;

use nekomata_support::plain_data::{self, Value};
use nekomata_support::song::NekomataSong;
use nekomata_support::{Disk, exported, in_game};
use picotron_support::{mark, note};
use pikutracker_core::project::{ChainEntry, ChainId, PhraseId, Project, SongRowMarks};

const SONG: &str = "songs/song.lua";
const TUNES: &str = "songs/song_tunes.lua";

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

fn song_rows_of_two_chain_rows(playing: &[bool]) -> Project {
    let mut project = Project::new();
    for (row, &plays) in playing.iter().enumerate() {
        if !plays {
            continue;
        }
        let chain = ChainId::new(row as u8);
        for chain_row in 0..2 {
            let phrase = PhraseId::new((row * 2 + chain_row) as u8);
            *project.phrase_mut(phrase).step_mut(0) = note(12, 0, 5);
            *project.chain_mut(chain).entry_mut(chain_row) = Some(ChainEntry::new(phrase));
        }
        project.set_song_cell(row, 0, Some(chain));
    }
    project
}

fn markers(song: &NekomataSong) -> Vec<&'static str> {
    song.rows
        .iter()
        .map(|row| match (row.loop_start, row.loop_back, row.stop) {
            (false, false, false) => "",
            (true, false, false) => "loop start",
            (false, true, false) => "loop back",
            (false, false, true) => "stop",
            (true, true, false) => "loop start, loop back",
            (true, false, true) => "loop start, stop",
            _ => "other",
        })
        .collect()
}

fn tunes_in_order(disk: &Disk) -> Vec<(String, usize)> {
    disk.tune_list(&in_game(TUNES));
    let table = plain_data::read(disk.written_file(&in_game(TUNES))).unwrap();
    table
        .named
        .into_iter()
        .map(|(name, value)| match value {
            Value::Number(row) => (name, row as usize),
            other => panic!("Tune `{name}` has {other:?}"),
        })
        .collect()
}

#[test]
fn a_loop_back_to_the_middle_of_a_tune_loops_from_its_loop_start() {
    let mut project = song_rows_of_two_chain_rows(&[true, true, true]);
    mark(&mut project, 1, LOOP_START);
    mark(&mut project, 2, LOOP_BACK);

    let song = exported(&project).song(&in_game(SONG));

    assert_eq!(markers(&song), ["", "", "loop start", "", "", "loop back"]);
}

#[test]
fn a_song_rows_stop_is_on_the_last_nekomata_row_of_its_chain_rows() {
    let mut project = song_rows_of_two_chain_rows(&[true, true, true]);
    mark(&mut project, 0, STOP);
    mark(&mut project, 1, LOOP_START);
    mark(&mut project, 2, LOOP_BACK);

    let song = exported(&project).song(&in_game(SONG));

    assert_eq!(
        markers(&song),
        ["", "stop", "loop start", "", "", "loop back"]
    );
}

#[test]
fn a_tune_that_ends_at_an_empty_song_row_stops_on_its_last_row() {
    let mut project = song_rows_of_two_chain_rows(&[true, false, true, true]);
    mark(&mut project, 3, LOOP_BACK);
    mark(&mut project, 2, LOOP_START);

    let song = exported(&project).song(&in_game(SONG));

    assert_eq!(
        markers(&song),
        ["", "stop", "loop start", "", "", "loop back"]
    );
}

#[test]
fn the_last_tune_stops_on_its_last_row() {
    let project = song_rows_of_two_chain_rows(&[true]);

    let song = exported(&project).song(&in_game(SONG));

    assert_eq!(markers(&song), ["", "stop"]);
}

#[test]
fn the_tune_list_gives_each_tune_its_first_nekomata_row_in_song_order() {
    let mut project = song_rows_of_two_chain_rows(&[true, true, false, true]);
    mark(&mut project, 0, STOP);
    project.set_tune_name(1, Some("boss".to_owned()));

    let disk = exported(&project);

    assert_eq!(
        tunes_in_order(&disk),
        [
            ("tune01".to_owned(), 0),
            ("boss".to_owned(), 2),
            ("tune03".to_owned(), 4),
        ]
    );
}

#[test]
fn a_loop_back_to_an_earlier_tune_is_written_as_it_is_in_one_tune() {
    let mut project = song_rows_of_two_chain_rows(&[true, true, true, true]);
    mark(&mut project, 0, LOOP_START);
    mark(&mut project, 1, STOP);
    mark(&mut project, 3, LOOP_BACK);

    let disk = exported(&project);

    assert_eq!(tunes_in_order(&disk), [("tune01".to_owned(), 0)]);
    assert_eq!(
        markers(&disk.song(&in_game(SONG))),
        ["loop start", "", "", "stop", "", "", "", "loop back"]
    );
}

#[test]
fn a_loop_back_to_an_empty_loop_start_stops_as_the_tracker_does() {
    let mut project = song_rows_of_two_chain_rows(&[false, true, true]);
    mark(&mut project, 0, LOOP_START);
    mark(&mut project, 2, LOOP_BACK);

    let song = exported(&project).song(&in_game(SONG));

    assert_eq!(markers(&song), ["", "", "", "stop"]);
}
