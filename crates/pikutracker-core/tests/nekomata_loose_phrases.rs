mod nekomata_support;
mod picotron_support;
mod support;

use nekomata_support::{
    Disk, GAME, PICO8_TICKS_PER_SECOND, exported, in_game, log_items, nekomata_export_into, opened,
};
use picotron_support::{fill_steps, note, project_playing};
use pikutracker_core::app::{Action, KeyContext, layout};
use pikutracker_core::project::{
    CustomInstrument, InstrumentSound, PhraseId, Project, Step, WaveformInstrument,
};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use support::{pane_text, status_line};

const BASS: u8 = 9;

fn with_loose_phrase(mut project: Project, id: u8, steps: &[Step]) -> Project {
    let phrase = project.phrase_mut(PhraseId::new(id));
    phrase.set_length(steps.len() as i32);
    fill_steps(phrase, steps);
    project
}

#[test]
fn a_loose_phrase_becomes_a_song_one_row_long_named_after_its_number() {
    let project = with_loose_phrase(Project::new(), 0x1A, &[note(12, 0, 5), note(14, 0, 7)]);

    let song = exported(&project).song(&in_game("songs/song_p1a.lua"));

    assert_eq!(song.rows.len(), 1);
    assert_eq!(song.notes_played_in_row(0, 0), ["C3", "D3"]);
}

#[test]
fn a_project_of_loose_phrases_and_no_song_exports_them_without_a_song_or_tune_list() {
    let project = with_loose_phrase(Project::new(), 2, &[note(12, 0, 5)]);
    let project = with_loose_phrase(project, 5, &[note(20, 0, 5)]);
    let mut disk = Disk::nekomata_project();
    let mut app = opened(&project, "song.ptrk", &mut disk);

    nekomata_export_into(&mut app, &mut disk, GAME);

    assert_eq!(status_line(&app).trim_end(), "EXPORTED TO GAME: 0 LOSSES.");
    let songs: Vec<&Path> = disk
        .written()
        .iter()
        .filter(|path| path.starts_with(in_game("songs")))
        .map(PathBuf::as_path)
        .collect();
    assert_eq!(
        songs,
        [in_game("songs/song_p02.lua"), in_game("songs/song_p05.lua")]
    );
}

#[test]
fn the_instruments_a_loose_phrase_plays_are_linked_and_written() {
    let project = with_loose_phrase(Project::new(), 3, &[note(12, 2, 5), note(14, 3, 5)]);

    let disk = exported(&project);

    let song = disk.song(&in_game("songs/song_p03.lua"));
    assert_eq!(
        song.instruments.values().collect::<Vec<_>>(),
        ["song_saw", "song_square"]
    );
    disk.instrument(&in_game("instruments/song_saw.lua"));
    disk.instrument(&in_game("instruments/song_square.lua"));
}

fn rising(length: u8) -> Vec<Step> {
    (0..length).map(|index| note(12 + index, 0, 5)).collect()
}

#[test]
fn a_loose_phrase_without_a_loop_plays_once_and_ends() {
    let project = with_loose_phrase(Project::new(), 4, &rising(3));

    let song = exported(&project).song(&in_game("songs/song_p04.lua"));

    assert_eq!(song.phrases["p04"].steps[2].commands, ["HOPFF"]);
    assert_eq!(song.notes_played_in_row(0, 0), ["C3", "C#3", "D3"]);
    assert!(!song.rows[0].loop_back);
}

#[test]
fn a_looping_loose_phrase_plays_its_lead_in_then_hops_to_its_loop_and_keeps_sounding() {
    let mut project = with_loose_phrase(Project::new(), 4, &rising(6));
    project.phrase_mut(PhraseId::new(4)).set_loop(4, 6);

    let song = exported(&project).song(&in_game("songs/song_p04.lua"));

    assert_eq!(song.phrases["p04"].steps[5].commands, ["HOP04"]);
    assert_eq!(
        song.notes_played_in_row(0, 0),
        ["C3", "C#3", "D3", "D#3", "E3", "F3"]
    );
    assert!(song.rows[0].loop_back);
    assert!(!song.rows[0].stop);
}

#[test]
fn a_loose_phrase_keeps_its_speed_at_4_steps_per_beat() {
    let mut project = with_loose_phrase(Project::new(), 4, &rising(4));
    project.phrase_mut(PhraseId::new(4)).set_speed(9);

    let song = exported(&project).song(&in_game("songs/song_p04.lua"));

    assert_eq!(song.phrases["p04"].steps_per_beat, 4.0);
    assert!((song.bpm - 60.0 * PICO8_TICKS_PER_SECOND / (4.0 * 9.0)).abs() < 1e-9);
}

#[test]
fn loose_phrases_are_left_out_of_the_tune_list_and_the_song() {
    let project = project_playing(&[(0, &[note(12, 0, 5)])], &[[Some(0), None, None, None]]);
    let project = with_loose_phrase(project, 7, &[note(20, 0, 5)]);

    let disk = exported(&project);

    assert_eq!(
        disk.tune_list(&in_game("song_tunes.lua")),
        BTreeMap::from([("tune01".to_owned(), 0)])
    );
    let song = disk.song(&in_game("songs/song.lua"));
    assert_eq!(song.phrases.keys().collect::<Vec<_>>(), ["p00"]);
    disk.song(&in_game("songs/song_p07.lua"));
}

#[test]
fn every_file_written_into_songs_is_a_nekomata_song() {
    let project = project_playing(&[(0, &[note(12, 0, 5)])], &[[Some(0), None, None, None]]);
    let project = with_loose_phrase(project, 7, &[note(20, 0, 5)]);

    let disk = exported(&project);

    let songs_folder = in_game("songs");
    let in_songs: Vec<&PathBuf> = disk
        .written()
        .iter()
        .filter(|path| path.starts_with(&songs_folder))
        .collect();
    assert_eq!(
        in_songs,
        [&in_game("songs/song.lua"), &in_game("songs/song_p07.lua")]
    );
    for path in in_songs {
        disk.song(path);
    }
}

fn loose_phrase_with_reverb() -> Project {
    let project = project_playing(&[(0, &[note(12, 0, 5)])], &[[Some(0), None, None, None]]);
    let mut project = with_loose_phrase(project, 7, &[note(20, 0, 5)]);
    project
        .phrase_mut(PhraseId::new(7))
        .filters_mut()
        .set_reverb(2);
    project
}

#[test]
fn a_loose_phrase_filter_is_a_loss_that_jumps_to_the_phrase() {
    let mut disk = Disk::nekomata_project();
    let mut app = opened(&loose_phrase_with_reverb(), "song.ptrk", &mut disk);
    nekomata_export_into(&mut app, &mut disk, GAME);

    assert_eq!(
        log_items(&mut app),
        ["PHRASE 07 LOSES REVERB ENTER GO TO PHRASE"]
    );
    app.apply(Action::FocusNext);
    app.apply(Action::Confirm);
    assert_eq!(app.key_context(), KeyContext::PhrasePitch);
    assert!(
        pane_text(&app, layout::PHRASE, 0).starts_with("PHRASE 07"),
        "{}",
        pane_text(&app, layout::PHRASE, 0)
    );
}

fn with_echoing_bass(mut project: Project) -> Project {
    project.set_custom_instrument(
        BASS,
        Some(CustomInstrument {
            name: Some("BASS".to_owned()),
            sound: InstrumentSound::Waveform(WaveformInstrument {
                reverb: 1,
                ..WaveformInstrument::default()
            }),
        }),
    );
    project
}

#[test]
fn a_waveform_instrument_two_loose_phrases_and_a_tune_play_is_one_loss_for_its_reverb() {
    let project = project_playing(&[(0, &[note(12, BASS, 5)])], &[[Some(0), None, None, None]]);
    let project = with_loose_phrase(project, 7, &[note(20, BASS, 5)]);
    let project = with_loose_phrase(with_echoing_bass(project), 8, &[note(22, BASS, 5)]);
    let mut disk = Disk::nekomata_project();
    let mut app = opened(&project, "song.ptrk", &mut disk);
    nekomata_export_into(&mut app, &mut disk, GAME);

    assert_eq!(
        log_items(&mut app),
        ["INSTRUMENT 9 BASS LOSES REVERB ENTER GO TO INSTRUMENT"]
    );
    let song = disk.song(&in_game("songs/song_p08.lua"));
    assert_eq!(
        song.instruments.values().collect::<Vec<_>>(),
        ["song_inst9_bass"]
    );
    disk.instrument(&in_game("instruments/song_inst9_bass.lua"));
}

#[test]
fn the_reverb_of_a_waveform_instrument_only_a_loose_phrase_plays_is_still_a_loss() {
    let project = with_echoing_bass(with_loose_phrase(Project::new(), 7, &[note(20, BASS, 5)]));
    let mut disk = Disk::nekomata_project();
    let mut app = opened(&project, "song.ptrk", &mut disk);
    nekomata_export_into(&mut app, &mut disk, GAME);

    assert_eq!(
        log_items(&mut app),
        ["INSTRUMENT 9 BASS LOSES REVERB ENTER GO TO INSTRUMENT"]
    );
    disk.instrument(&in_game("instruments/song_inst9_bass.lua"));
}

const ARP_FAST: u8 = 6;

#[test]
fn a_loose_phrase_arpeggio_too_fine_for_its_loop_is_a_loss_that_jumps_to_its_note() {
    let mut steps = rising(16);
    steps.extend([12, 16, 19, 24].map(|pitch| Step::new(pitch, 0, 5, ARP_FAST).unwrap()));
    let mut project = with_loose_phrase(Project::new(), 7, &steps);
    let phrase = project.phrase_mut(PhraseId::new(7));
    phrase.set_speed(64);
    phrase.set_loop(16, 20);
    let mut disk = Disk::nekomata_project();
    let mut app = opened(&project, "song.ptrk", &mut disk);
    nekomata_export_into(&mut app, &mut disk, GAME);

    assert_eq!(
        log_items(&mut app),
        [
            "PHRASE 07 STEP 10 LOSES ITS ARPEGGIO ENTER GO TO NOTE",
            "PHRASE 07 REPLAYS ITS LEAD-IN ENTER GO TO PHRASE",
        ]
    );
    app.apply(Action::FocusNext);
    app.apply(Action::Confirm);
    assert_eq!(app.key_context(), KeyContext::PhrasePitch);
    assert!(
        pane_text(&app, layout::PHRASE, 0).starts_with("PHRASE 07"),
        "{}",
        pane_text(&app, layout::PHRASE, 0)
    );
    app.apply(Action::PianoKey(0));
    let phrase = app.project().phrase(PhraseId::new(7));
    let changed: Vec<usize> = (0..steps.len())
        .filter(|&index| phrase.step(index) != steps[index])
        .collect();
    assert_eq!(changed, [16]);
}

fn exported_in_app(project: &Project) -> pikutracker_core::app::App {
    let mut disk = Disk::nekomata_project();
    let mut app = opened(project, "song.ptrk", &mut disk);
    nekomata_export_into(&mut app, &mut disk, GAME);
    app
}

#[test]
fn a_looping_loose_phrase_with_a_lead_in_replays_it_and_is_a_loss_that_jumps_to_the_phrase() {
    let mut project = with_loose_phrase(Project::new(), 0x1A, &rising(6));
    project.phrase_mut(PhraseId::new(0x1A)).set_loop(4, 6);
    let mut app = exported_in_app(&project);

    assert_eq!(
        log_items(&mut app),
        ["PHRASE 1A REPLAYS ITS LEAD-IN ENTER GO TO PHRASE"]
    );
    app.apply(Action::FocusNext);
    app.apply(Action::Confirm);
    assert_eq!(app.key_context(), KeyContext::PhrasePitch);
    assert!(
        pane_text(&app, layout::PHRASE, 0).starts_with("PHRASE 1A"),
        "{}",
        pane_text(&app, layout::PHRASE, 0)
    );
}

#[test]
fn a_looping_loose_phrase_whose_loop_starts_at_step_0_is_not_a_loss() {
    let mut project = with_loose_phrase(Project::new(), 0x1A, &rising(6));
    project.phrase_mut(PhraseId::new(0x1A)).set_loop(0, 6);
    let app = exported_in_app(&project);

    assert!(
        status_line(&app).starts_with("EXPORTED TO GAME: 0 LOSSES."),
        "{}",
        status_line(&app)
    );
}
