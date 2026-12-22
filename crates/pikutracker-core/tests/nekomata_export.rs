mod nekomata_support;
mod picotron_support;
mod support;

use nekomata_support::song::{NekomataEntry, REST, TIE};
use nekomata_support::{
    Disk, GAME, USE_THIS_FOLDER, exported, in_game, log_items, nekomata_export_into, opened,
    right_slot_lines,
};
use picotron_support::{note, project_playing};
use pikutracker_core::app::{Action, App, KeyContext};
use pikutracker_core::keymap::{KeyHint, Keymap, Preset};
use pikutracker_core::project::{ChainEntry, ChainId, PhraseId, Project, Step};
use pikutracker_core::synth::{SAMPLE_RATE, SAMPLES_PER_TICK};
use std::collections::BTreeMap;
use support::status_line;

const SONG: &str = "songs/song.lua";
const TUNES: &str = "songs/song_tunes.lua";

fn one_note_project() -> Project {
    project_playing(&[(0, &[note(12, 2, 5)])], &[[Some(0), None, None, None]])
}

fn ticks_per_second() -> f64 {
    f64::from(SAMPLE_RATE) / f64::from(SAMPLES_PER_TICK)
}

#[test]
fn the_nekomata_export_hint_names_the_key_bound_in_config_ron() {
    let keys = BTreeMap::from([("NekomataExport".to_owned(), "Ctrl+Alt+N".to_owned())]);
    let (keymap, problems) = Keymap::rebound(Preset::PcTracker, &keys);
    assert_eq!(problems, []);

    let hint = keymap.hint_line(
        KeyContext::Navigation,
        &[KeyHint::named(&Action::NekomataExport)],
    );

    assert_eq!(hint, "^ALT+N NEKOMATA EXPORT");
}

#[test]
fn nekomata_export_opens_the_file_list_to_pick_a_folder() {
    let mut disk = Disk::nekomata_project();
    let mut app = opened(&one_note_project(), "song.ptrk", &mut disk);

    app.apply(Action::NekomataExport);
    disk.serve(&mut app);

    let lines = right_slot_lines(&app);
    assert_eq!(lines[0], "NEKOMATA FOLDER");
    assert!(lines.contains(&format!(">{USE_THIS_FOLDER}")), "{lines:#?}");
    assert!(lines.contains(&format!(" {GAME}/")), "{lines:#?}");
}

#[test]
fn a_folder_without_main_lua_is_refused_and_nothing_is_written() {
    let mut disk = Disk::empty().with(&in_game("readme.txt"), "");
    let mut app = opened(&one_note_project(), "song.ptrk", &mut disk);

    nekomata_export_into(&mut app, &mut disk, GAME);

    assert!(disk.written().is_empty(), "{:?}", disk.written());
    assert_eq!(
        log_items(&mut app),
        ["CANNOT USE GAME: NOT A NEKOMATA PROJECT, IT HAS NO MAIN.LUA"]
    );
}

#[test]
fn a_project_with_neither_a_song_nor_a_loose_phrase_is_refused_and_nothing_is_written() {
    let mut disk = Disk::nekomata_project();
    let mut app = opened(&Project::new(), "song.ptrk", &mut disk);

    app.apply(Action::NekomataExport);
    disk.serve(&mut app);

    assert!(disk.written().is_empty(), "{:?}", disk.written());
    assert_eq!(log_items(&mut app), ["NOTHING TO EXPORT"]);
}

#[test]
fn a_one_tune_song_is_written_with_a_tune_list_that_starts_it_at_row_0() {
    let disk = exported(&one_note_project());

    disk.song(&in_game(SONG));
    assert_eq!(
        disk.tune_list(&in_game(TUNES)),
        BTreeMap::from([("tune01".to_owned(), 0)])
    );
}

#[test]
fn the_tune_list_names_a_named_tune_by_its_name() {
    let mut project = one_note_project();
    project.set_tune_name(0, Some("title-theme".to_owned()));

    let disk = exported(&project);

    assert_eq!(
        disk.tune_list(&in_game(TUNES)),
        BTreeMap::from([("title-theme".to_owned(), 0)])
    );
}

#[test]
fn file_names_carry_the_project_file_name_made_lowercase_and_safe() {
    let mut disk = Disk::nekomata_project();
    let mut app = opened(&one_note_project(), "My Song-2.ptrk", &mut disk);

    nekomata_export_into(&mut app, &mut disk, GAME);

    let song = disk.song(&in_game("songs/my_song_2.lua"));
    disk.tune_list(&in_game("songs/my_song_2_tunes.lua"));
    assert_eq!(song.instruments["saw"], "my_song_2_saw");
    disk.instrument(&in_game("instruments/my_song_2_saw.lua"));
}

#[test]
fn an_untitled_project_is_written_as_untitled() {
    let mut disk = Disk::nekomata_project();
    let mut app = App::with_project(one_note_project());

    nekomata_export_into(&mut app, &mut disk, GAME);

    disk.song(&in_game("songs/untitled.lua"));
    disk.tune_list(&in_game("songs/untitled_tunes.lua"));
}

fn two_chain_rows() -> Project {
    let mut project = Project::new();
    for (id, pitch) in [(0, 12), (1, 14), (2, 24), (3, 26), (0x1a, 36)] {
        *project.phrase_mut(PhraseId::new(id)).step_mut(0) = note(pitch, 0, 7);
    }
    for (chain, phrases) in [(0, [0, 1]), (1, [2, 3])] {
        for (entry, phrase) in phrases.into_iter().enumerate() {
            *project.chain_mut(ChainId::new(chain)).entry_mut(entry) =
                Some(ChainEntry::new(PhraseId::new(phrase)));
        }
    }
    *project.chain_mut(ChainId::new(2)).entry_mut(0) = Some(ChainEntry::new(PhraseId::new(0x1a)));
    project.set_song_cell(0, 0, Some(ChainId::new(0)));
    project.set_song_cell(0, 1, Some(ChainId::new(1)));
    project.set_song_cell(0, 3, Some(ChainId::new(2)));
    project
}

#[test]
fn each_chain_row_becomes_one_nekomata_row_of_one_entry_chains_named_after_the_phrases() {
    let song = exported(&two_chain_rows()).song(&in_game(SONG));

    assert_eq!(song.rows.len(), 2);
    let phrase_of =
        |row: usize, track: usize| song.entries(row, track).map(|entries| entries.to_vec());
    let entry = |phrase: &str| {
        Some(vec![NekomataEntry {
            phrase: phrase.to_owned(),
            transpose: 0,
        }])
    };
    assert_eq!(phrase_of(0, 0), entry("p00"));
    assert_eq!(phrase_of(0, 1), entry("p02"));
    assert_eq!(phrase_of(0, 2), None);
    assert_eq!(phrase_of(0, 3), entry("p1a"));
    assert_eq!(phrase_of(1, 0), entry("p01"));
    assert_eq!(phrase_of(1, 1), entry("p03"));
    assert_eq!(phrase_of(1, 2), None);
    assert_eq!(phrase_of(1, 3), None);
}

#[test]
fn steps_keep_pitch_instrument_and_volume_and_volume_0_is_a_rest() {
    let project = project_playing(
        &[(
            0,
            &[
                note(12, 2, 5),
                note(33, 0, 7),
                Step::new(40, 3, 0, 0).unwrap(),
                note(63, 7, 1),
            ],
        )],
        &[[Some(0), None, None, None]],
    );

    let song = exported(&project).song(&in_game(SONG));

    let steps = song.played_steps(0, 0);
    let sounding: Vec<(&str, f64, &str)> = [0, 1, 3]
        .iter()
        .map(|&index| {
            let step = &steps[index];
            (step.note.as_str(), step.volume, step.instrument.as_str())
        })
        .collect();
    assert_eq!(
        sounding,
        [
            ("C3", 5.0 / 7.0, "saw"),
            ("A4", 1.0, "triangle"),
            ("D#7", 1.0 / 7.0, "phaser"),
        ]
    );
    assert_eq!(steps[2].note, REST);
    assert!(steps[4..].iter().all(|step| step.note == REST));
    assert_eq!(steps.len(), 16);
}

#[test]
fn the_tempo_puts_the_speed_at_4_steps_per_beat() {
    let mut project = one_note_project();
    project.phrase_mut(PhraseId::new(0)).set_speed(12);

    let song = exported(&project).song(&in_game(SONG));

    let bpm = 60.0 * ticks_per_second() / (4.0 * 12.0);
    assert!((song.bpm - bpm).abs() < 1e-6, "{} {bpm}", song.bpm);
    assert_eq!(song.phrase_at(0, 0).unwrap().steps_per_beat, 4.0);
}

#[test]
fn all_4_tracks_are_written_whatever_is_muted_or_soloed() {
    let project = project_playing(
        &[
            (0, &[note(12, 0, 5)]),
            (1, &[note(14, 0, 5)]),
            (2, &[note(16, 0, 5)]),
            (3, &[note(17, 0, 5)]),
        ],
        &[[Some(0), Some(1), Some(2), Some(3)]],
    );
    let mut disk = Disk::nekomata_project();
    let mut app = opened(&project, "song.ptrk", &mut disk);
    app.apply(Action::Mute { track_number: 2 });
    app.apply(Action::Solo { track_number: 4 });

    nekomata_export_into(&mut app, &mut disk, GAME);

    let song = disk.song(&in_game(SONG));
    let first_notes: Vec<String> = (0..4)
        .map(|track| song.played_steps(0, track)[0].note.clone())
        .collect();
    assert_eq!(first_notes, ["C3", "D3", "E3", "F3"]);
}

#[test]
fn each_built_in_instrument_used_is_written_as_an_instrument_file_on_a_synth_model() {
    let project = project_playing(
        &[(0, &[note(12, 1, 5), note(12, 6, 5)])],
        &[[Some(0), None, None, None]],
    );

    let disk = exported(&project);

    let song = disk.song(&in_game(SONG));
    assert_eq!(
        song.instruments,
        BTreeMap::from([
            ("noise".to_owned(), "song_noise".to_owned()),
            ("tilted_saw".to_owned(), "song_tilted_saw".to_owned()),
        ])
    );
    for file in [
        "instruments/song_noise.lua",
        "instruments/song_tilted_saw.lua",
    ] {
        assert_eq!(disk.instrument(&in_game(file)).models.len(), 1);
    }
    let written_instruments = disk
        .written()
        .iter()
        .filter(|path| path.starts_with(in_game("instruments")))
        .count();
    assert_eq!(written_instruments, 2);
}

#[test]
fn an_instrument_file_that_exists_is_left_untouched() {
    let tuned = "return { model = synth.FM2 }";
    let mut disk = Disk::nekomata_project().with(&in_game("instruments/song_saw.lua"), tuned);
    let mut app = opened(&one_note_project(), "song.ptrk", &mut disk);

    nekomata_export_into(&mut app, &mut disk, GAME);

    disk.song(&in_game(SONG));
    assert!(
        !disk
            .written()
            .contains(&in_game("instruments/song_saw.lua"))
    );
    assert_eq!(disk.file(&in_game("instruments/song_saw.lua")), Some(tuned));
}

#[test]
fn the_done_message_names_the_folder_and_the_number_of_losses() {
    let mut disk = Disk::nekomata_project();
    let mut app = opened(&one_note_project(), "song.ptrk", &mut disk);

    nekomata_export_into(&mut app, &mut disk, GAME);

    assert!(
        status_line(&app).starts_with("EXPORTED TO GAME: 0 LOSSES."),
        "{}",
        status_line(&app)
    );
}

#[test]
fn a_failed_write_is_shown_in_the_log_with_its_path_and_reason() {
    let mut disk = Disk::nekomata_project().failing_to_write(&in_game(SONG), "permission denied");
    let mut app = opened(&one_note_project(), "song.ptrk", &mut disk);

    nekomata_export_into(&mut app, &mut disk, GAME);

    let path = in_game(SONG).display().to_string();
    let failure = format!("CANNOT EXPORT TO {path}: PERMISSION DENIED");
    assert!(
        status_line(&app).starts_with(&format!("! {failure}")),
        "{}",
        status_line(&app)
    );
    let unwrapped: Vec<String> = log_items(&mut app)
        .iter()
        .map(|item| item.replace(' ', ""))
        .collect();
    assert_eq!(unwrapped, [failure.replace(' ', "")]);
}

fn one_phrase_project(steps: &[Step]) -> Project {
    project_playing(&[(0, steps)], &[[Some(0), None, None, None]])
}

fn slide(pitch: u8, instrument: u8, volume: u8) -> Step {
    Step::new(pitch, instrument, volume, 1).unwrap()
}

#[test]
fn a_step_repeating_the_previous_pitch_and_instrument_is_a_tie() {
    let project = one_phrase_project(&[note(12, 2, 5), note(12, 2, 5)]);

    let song = exported(&project).song(&in_game(SONG));

    let steps = &song.phrase_at(0, 0).unwrap().steps;
    assert_eq!(steps[0].note, "C3");
    assert_eq!(steps[1].note, TIE);
    assert_eq!(song.played_steps(0, 0)[1].volume, 5.0 / 7.0);
}

#[test]
fn a_tie_carries_its_volume_when_the_volume_changes() {
    let project = one_phrase_project(&[note(12, 2, 5), note(12, 2, 3), note(12, 2, 7)]);

    let song = exported(&project).song(&in_game(SONG));

    let played: Vec<(String, f64)> = song.played_steps(0, 0)[..3]
        .iter()
        .map(|step| (step.note.clone(), step.volume))
        .collect();
    assert_eq!(
        played,
        [
            ("C3".to_owned(), 5.0 / 7.0),
            (TIE.to_owned(), 3.0 / 7.0),
            (TIE.to_owned(), 1.0),
        ]
    );
}

#[test]
fn a_repeat_after_a_rest_or_on_another_instrument_is_struck_again() {
    let project = one_phrase_project(&[
        note(12, 2, 5),
        Step::default(),
        note(12, 2, 5),
        note(12, 3, 5),
    ]);

    let song = exported(&project).song(&in_game(SONG));

    let notes: Vec<String> = song.played_steps(0, 0)[..4]
        .iter()
        .map(|step| step.note.clone())
        .collect();
    assert_eq!(notes, ["C3", REST, "C3", "C3"]);
}

#[test]
fn a_slide_to_volume_0_after_a_sounding_step_glides_at_the_previous_volume() {
    let project = one_phrase_project(&[note(12, 2, 5), slide(19, 2, 0)]);

    let song = exported(&project).song(&in_game(SONG));

    let step = &song.phrase_at(0, 0).unwrap().steps[1];
    assert_eq!(step.note, "G3");
    assert_eq!(step.commands, ["PSL06"]);
    assert_eq!(song.played_steps(0, 0)[1].volume, 5.0 / 7.0);
}

#[test]
fn a_slide_to_volume_0_after_a_silent_step_stays_a_rest() {
    let project = one_phrase_project(&[
        note(12, 2, 5),
        Step::default(),
        slide(19, 2, 0),
        note(12, 2, 5),
        slide(19, 2, 0),
        slide(21, 2, 0),
    ]);

    let song = exported(&project).song(&in_game(SONG));

    let notes: Vec<String> = song.played_steps(0, 0)[..6]
        .iter()
        .map(|step| step.note.clone())
        .collect();
    assert_eq!(notes, ["C3", REST, REST, "C3", "G3", REST]);
}

#[test]
fn a_slide_to_volume_0_on_the_held_pitch_is_a_tie_at_the_previous_volume() {
    let project = one_phrase_project(&[note(12, 2, 5), slide(12, 2, 0)]);

    let song = exported(&project).song(&in_game(SONG));

    let step = &song.phrase_at(0, 0).unwrap().steps[1];
    assert_eq!(step.note, TIE);
    assert_eq!(step.commands, Vec::<String>::new());
    assert_eq!(song.played_steps(0, 0)[1].volume, 5.0 / 7.0);
}
