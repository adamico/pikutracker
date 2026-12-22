mod nekomata_support;
mod picotron_support;
mod support;

use nekomata_support::{
    Disk, GAME, PICO8_TICKS_PER_SECOND, exported, in_game, nekomata_export_into, opened,
};
use picotron_support::{note, project_playing};
use pikutracker_core::project::{ChainEntry, ChainId, PhraseId, Project, Step};
use support::status_line;

const SONG: &str = "songs/song.lua";
const VIBRATO: u8 = 2;

fn phrase_of_length(project: &mut Project, id: u8, length: i32) {
    let phrase = project.phrase_mut(PhraseId::new(id));
    phrase.set_length(length);
    for index in 0..length as usize {
        *phrase.step_mut(index) = note(12 + index as u8, 0, 5);
    }
}

#[test]
fn a_phrase_without_a_loop_beside_a_longer_one_plays_once_and_falls_silent() {
    let mut project = project_playing(&[(0, &[]), (1, &[])], &[[Some(0), Some(1), None, None]]);
    phrase_of_length(&mut project, 0, 16);
    phrase_of_length(&mut project, 1, 32);

    let song = exported(&project).song(&in_game(SONG));

    let short = song.notes_played_in_row(0, 0);
    assert_eq!(short.len(), 16);
    assert_eq!(short[0], "C3");
    assert_eq!(short[15], "D#4");
    assert_eq!(song.notes_played_in_row(0, 1).len(), 32);
}

#[test]
fn a_phrase_loop_plays_its_lead_in_once_then_repeats_until_the_row_ends() {
    let mut project = project_playing(&[(0, &[]), (1, &[])], &[[Some(0), Some(1), None, None]]);
    phrase_of_length(&mut project, 0, 6);
    project.phrase_mut(PhraseId::new(0)).set_loop(4, 6);
    phrase_of_length(&mut project, 1, 12);

    let song = exported(&project).song(&in_game(SONG));

    assert_eq!(
        song.notes_played_in_row(0, 0),
        [
            "C3", "C#3", "D3", "D#3", "E3", "F3", "E3", "F3", "E3", "F3", "E3", "F3"
        ]
    );
}

fn chain_of_transposes(project: &mut Project, chain: u8, phrase: u8, transposes: &[i32]) {
    for (row, &semitones) in transposes.iter().enumerate() {
        let mut entry = ChainEntry::new(PhraseId::new(phrase));
        entry.set_transpose(semitones);
        *project.chain_mut(ChainId::new(chain)).entry_mut(row) = Some(entry);
    }
}

#[test]
fn each_phrase_and_transpose_pair_gets_one_chain_that_keeps_the_transpose() {
    let mut project = project_playing(&[(0, &[note(12, 0, 5)])], &[[Some(1), Some(2), None, None]]);
    chain_of_transposes(&mut project, 1, 0, &[0, 5, -12, -128]);
    chain_of_transposes(&mut project, 2, 0, &[5, 5, 127, 0]);

    let song = exported(&project).song(&in_game(SONG));

    let entry = |row: usize, track: usize| {
        let [entry] = song.entries(row, track).unwrap() else {
            panic!("row {row} track {track} holds more than one entry");
        };
        (entry.phrase.as_str(), entry.transpose)
    };
    let kept: Vec<_> = (0..4).map(|row| [entry(row, 0), entry(row, 1)]).collect();
    assert_eq!(
        kept,
        [
            [("p00", 0), ("p00", 5)],
            [("p00", 5), ("p00", 5)],
            [("p00", -12), ("p00", 127)],
            [("p00", -128), ("p00", 0)],
        ]
    );
    assert_eq!(song.cell(1, 0), song.cell(0, 1));
    assert_eq!(song.cell(0, 0), song.cell(3, 1));
    assert_eq!(song.chains.len(), 5);
}

#[test]
fn an_empty_chain_entry_is_an_empty_cell() {
    let mut project = project_playing(&[(0, &[note(12, 0, 5)])], &[[Some(1), Some(2), None, None]]);
    chain_of_transposes(&mut project, 1, 0, &[0, 0]);
    chain_of_transposes(&mut project, 2, 0, &[0]);

    let song = exported(&project).song(&in_game(SONG));

    assert_eq!(song.rows.len(), 2);
    assert_eq!(
        song.rows[1].cells,
        [Some("p00".to_owned()), None, None, None]
    );
}

fn row_of_a_looping_phrase_beside(project: &mut Project, looping_speed: i32) {
    phrase_of_length(project, 0, 16);
    let looping = project.phrase_mut(PhraseId::new(0));
    looping.set_loop(8, 16);
    looping.set_speed(looping_speed);
    phrase_of_length(project, 1, 6);
    *project.chain_mut(ChainId::new(0)).entry_mut(1) = Some(ChainEntry::new(PhraseId::new(0)));
}

#[test]
fn a_looping_phrase_longer_than_its_chain_row_is_cut_to_the_row_for_that_row_only() {
    let mut project = project_playing(&[(0, &[]), (1, &[])], &[[Some(0), Some(1), None, None]]);
    row_of_a_looping_phrase_beside(&mut project, 16);

    let disk = exported(&project);

    let song = disk.song(&in_game(SONG));
    let short = song.phrase_at(0, 1).unwrap();
    assert_eq!(song.row_beats(0), 6.0 / short.steps_per_beat);
    assert_eq!(
        song.notes_played_in_row(0, 0),
        ["C3", "C#3", "D3", "D#3", "E3", "F3"]
    );
    assert_eq!(song.phrase_at(0, 0).unwrap().steps.len(), 6);
    assert_eq!(song.phrase_at(1, 0).unwrap().steps.len(), 16);
    assert_eq!(song.notes_played_in_row(1, 0).len(), 16);
}

#[test]
fn a_cut_copy_of_a_phrase_at_another_speed_keeps_the_row_length() {
    let mut project = project_playing(&[(0, &[]), (1, &[])], &[[Some(0), Some(1), None, None]]);
    row_of_a_looping_phrase_beside(&mut project, 10);

    let song = exported(&project).song(&in_game(SONG));

    let short = song.phrase_at(0, 1).unwrap();
    assert!((song.row_beats(0) - 6.0 / short.steps_per_beat).abs() < 1e-9);
    assert_eq!(song.phrase_at(0, 0).unwrap().steps.len(), 9);
}

#[test]
fn a_cut_copy_is_not_a_loss() {
    let mut project = project_playing(&[(0, &[]), (1, &[])], &[[Some(0), Some(1), None, None]]);
    row_of_a_looping_phrase_beside(&mut project, 16);
    let mut disk = Disk::nekomata_project();
    let mut app = opened(&project, "song.ptrk", &mut disk);

    nekomata_export_into(&mut app, &mut disk, GAME);

    assert!(
        status_line(&app).starts_with("EXPORTED TO GAME: 0 LOSSES."),
        "{}",
        status_line(&app)
    );
}

#[test]
fn a_transposed_cut_copy_keeps_its_transpose_under_a_name_nekomata_accepts() {
    let mut project = project_playing(&[(0, &[]), (1, &[])], &[[Some(0), Some(1), None, None]]);
    row_of_a_looping_phrase_beside(&mut project, 16);
    for (row, semitones) in [(0, -128), (1, 100)] {
        let entry = project.chain_mut(ChainId::new(0)).entry_mut(row);
        entry.as_mut().unwrap().set_transpose(semitones);
    }

    let song = exported(&project).song(&in_game(SONG));

    let transposes: Vec<(usize, i32)> = (0..2)
        .map(|row| {
            let entry = &song.entries(row, 0).unwrap()[0];
            (song.phrases[&entry.phrase].steps.len(), entry.transpose)
        })
        .collect();
    assert_eq!(transposes, [(6, -128), (16, 100)]);
}

#[test]
fn a_last_step_with_an_effect_still_ends_the_phrase() {
    let mut project = project_playing(&[(0, &[])], &[[Some(0), None, None, None]]);
    phrase_of_length(&mut project, 0, 4);
    *project.phrase_mut(PhraseId::new(0)).step_mut(3) = Step::new(12, 0, 5, VIBRATO).unwrap();

    let song = exported(&project).song(&in_game(SONG));

    let last = song.phrase_at(0, 0).unwrap().steps.last().unwrap();
    assert_eq!(last.note, "C3");
    assert!(last.commands.contains(&"HOPFF".to_owned()), "{last:?}");
    assert!(
        last.commands
            .iter()
            .any(|command| command.starts_with("PVB")),
        "{last:?}"
    );
}

#[test]
fn a_looping_phrase_whose_first_step_outlasts_its_chain_row_never_lengthens_the_row() {
    let mut project = project_playing(&[(0, &[]), (1, &[])], &[[Some(0), Some(1), None, None]]);
    row_of_a_looping_phrase_beside(&mut project, 16);
    project.phrase_mut(PhraseId::new(1)).set_speed(1);

    let song = exported(&project).song(&in_game(SONG));

    let seconds_of_row_0 = song.row_beats(0) * 60.0 / song.bpm;
    let six_ticks = 6.0 / PICO8_TICKS_PER_SECOND;
    assert!(
        (seconds_of_row_0 - six_ticks).abs() < 1e-9,
        "{seconds_of_row_0} != {six_ticks}"
    );
    assert_eq!(song.notes_played_in_row(0, 0), ["C3"]);
}
