mod nekomata_support;
mod picotron_support;
mod support;

use nekomata_support::song::NekomataSong;
use nekomata_support::{exported, in_game};
use picotron_support::{note, project_playing};
use pikutracker_core::project::{PhraseId, Project};

const SONG: &str = "songs/song.lua";

const PICO8_TICKS_PER_SECOND: f64 = 22_050.0 / 183.0;

fn bpm_at_4_steps_per_beat(speed: u8) -> f64 {
    60.0 * PICO8_TICKS_PER_SECOND / (4.0 * f64::from(speed))
}

fn assert_close(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 1e-9, "{actual} != {expected}");
}

fn side_by_side(phrases: &[(u8, u8, i32, bool)]) -> Project {
    let steps = [note(12, 0, 7)];
    let ids: Vec<(u8, &[_])> = phrases.iter().map(|&(id, ..)| (id, &steps[..])).collect();
    let mut cells = [None; 4];
    for (track, &(id, ..)) in phrases.iter().enumerate() {
        cells[track] = Some(id);
    }
    let mut project = project_playing(&ids, &[cells]);
    for &(id, speed, length, loops) in phrases {
        let phrase = project.phrase_mut(PhraseId::new(id));
        phrase.set_speed(i32::from(speed));
        phrase.set_length(length);
        if loops {
            phrase.set_loop(0, length);
        }
    }
    project
}

fn song_of(project: &Project) -> NekomataSong {
    exported(project).song(&in_game(SONG))
}

#[test]
fn a_looping_phrase_cut_short_by_its_chain_row_counts_only_the_steps_it_plays() {
    let project = side_by_side(&[(0, 4, 16, false), (1, 8, 32, true)]);

    let song = song_of(&project);

    assert_close(song.bpm, bpm_at_4_steps_per_beat(4));
}

#[test]
fn a_looping_phrase_counts_every_step_its_repeats_play() {
    let project = side_by_side(&[(0, 2, 32, false), (1, 1, 8, true)]);

    let song = song_of(&project);

    assert_close(song.bpm, bpm_at_4_steps_per_beat(1));
}

#[test]
fn a_chain_played_by_several_song_rows_counts_once_for_each() {
    let mut project = project_playing(
        &[(0, &[note(12, 0, 7)]), (1, &[note(12, 0, 7)])],
        &[
            [Some(0), None, None, None],
            [Some(1), None, None, None],
            [Some(1), None, None, None],
        ],
    );
    project.phrase_mut(PhraseId::new(0)).set_speed(3);
    project.phrase_mut(PhraseId::new(0)).set_length(24);
    project.phrase_mut(PhraseId::new(1)).set_speed(6);
    project.phrase_mut(PhraseId::new(1)).set_length(16);

    let song = song_of(&project);

    assert_close(song.bpm, bpm_at_4_steps_per_beat(6));
}

#[test]
fn every_other_phrase_gets_the_exact_steps_per_beat_its_speed_needs() {
    let project = side_by_side(&[(0, 6, 32, false), (1, 6, 32, false), (2, 9, 16, false)]);

    let song = song_of(&project);

    assert_close(song.bpm, bpm_at_4_steps_per_beat(6));
    assert_close(song.phrase_at(0, 0).unwrap().steps_per_beat, 4.0);
    assert_close(song.phrase_at(0, 2).unwrap().steps_per_beat, 8.0 / 3.0);
}

fn seconds_of_row(song: &NekomataSong, row: usize) -> f64 {
    let longest_beats = (0..4)
        .filter_map(|track| song.phrase_at(row, track))
        .map(|phrase| phrase.steps.len() as f64 / phrase.steps_per_beat)
        .fold(0.0, f64::max);
    longest_beats * 60.0 / song.bpm
}

#[test]
fn rows_of_phrases_at_different_speeds_last_as_long_as_their_chain_rows() {
    let mut project = project_playing(
        &[
            (0, &[note(12, 0, 7)]),
            (1, &[note(14, 0, 7)]),
            (2, &[note(16, 0, 7)]),
        ],
        &[
            [Some(0), Some(1), None, None],
            [Some(2), None, None, None],
            [Some(1), None, None, None],
        ],
    );
    for (id, speed, length) in [(0, 4, 16), (1, 7, 12), (2, 5, 20)] {
        let phrase = project.phrase_mut(PhraseId::new(id));
        phrase.set_speed(speed);
        phrase.set_length(length);
    }

    let song = song_of(&project);

    assert_eq!(song.rows.len(), 3);
    for (row, ticks) in [(0, 84.0), (1, 100.0), (2, 84.0)] {
        assert_close(seconds_of_row(&song, row), ticks / PICO8_TICKS_PER_SECOND);
    }
}
