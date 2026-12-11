mod c64_support;
mod picotron_support;
mod support;

use c64_support::{GoatSong, PatternRow, TEMPO, exported_in_app, exported_song, log_items};
use picotron_support::{note, project_playing};
use pikutracker_core::app::{Action, Direction, KeyContext, layout};
use pikutracker_core::project::{
    CustomInstrument, InstrumentSound, PhraseId, Project, Step, WaveformInstrument,
};
use support::{pane_text, status_line};

fn sized(mut project: Project, id: u8, length: i32) -> Project {
    project.phrase_mut(PhraseId::new(id)).set_length(length);
    project
}

fn one_phrase(steps: &[Step]) -> Project {
    sized(
        project_playing(&[(0, steps)], &[[Some(0), None, None, None]]),
        0,
        steps.len() as i32,
    )
}

fn sustain_of(song: &GoatSong, row: &PatternRow) -> u8 {
    song.instruments[usize::from(row.instrument) - 1].sustain_release >> 4
}

fn played_sustains(song: &GoatSong) -> Vec<u8> {
    song.voice_patterns(0, 0)
        .concat()
        .iter()
        .filter(|row| row.instrument != 0)
        .map(|row| sustain_of(song, row))
        .collect()
}

#[test]
fn a_note_plays_on_an_instrument_whose_sustain_level_rises_with_its_volume() {
    let song = exported_song(one_phrase(&[
        note(12, 0, 1),
        note(13, 0, 2),
        note(14, 0, 3),
        note(15, 0, 4),
        note(16, 0, 5),
        note(17, 0, 6),
        note(18, 0, 7),
    ]));

    assert_eq!(played_sustains(&song), [0x2, 0x4, 0x6, 0x9, 0xB, 0xD, 0xF]);
}

#[test]
fn only_the_instrument_and_volume_pairs_played_get_an_instrument() {
    let song = exported_song(one_phrase(&[
        note(12, 0, 5),
        note(14, 0, 5),
        note(14, 0, 2),
        note(16, 2, 3),
        note(17, 0, 5),
    ]));

    let sustains: Vec<u8> = song
        .instruments
        .iter()
        .map(|instrument| instrument.sustain_release >> 4)
        .collect();
    assert_eq!(sustains, [0xB, 0x6]);
    assert_eq!(played_sustains(&song), [0xB, 0xB, 0x6, 0xB]);
}

#[test]
fn a_held_note_keeps_the_volume_it_started_at() {
    let song = exported_song(one_phrase(&[
        note(12, 0, 7),
        note(12, 0, 5),
        note(12, 0, 3),
    ]));

    assert_eq!(song.instruments.len(), 1);
    assert_eq!(played_sustains(&song), [0xF]);
}

#[test]
fn each_phrase_holding_a_note_at_another_volume_is_one_loss_that_jumps_to_its_first_such_step() {
    let held_quieter = [note(12, 0, 7), note(12, 0, 5), note(12, 0, 3)];
    let mut project = project_playing(
        &[(0, &held_quieter), (1, &[note(14, 0, 4), note(14, 0, 4)])],
        &[[Some(0), Some(1), None, None], [Some(0), None, None, None]],
    );
    project.phrase_mut(PhraseId::new(0)).set_length(3);
    project.phrase_mut(PhraseId::new(1)).set_length(2);
    let mut app = exported_in_app(project);

    assert!(
        status_line(&app).starts_with("! EXPORTED TO MUSIC.SNG: 1 LOSS."),
        "{}",
        status_line(&app)
    );
    assert_eq!(
        log_items(&app),
        ["PHRASE 00 LOSES VOLUME CHANGES ON HELD NOTES ENTER GO TO NOTE"]
    );
    app.apply(Action::FocusNext);
    app.apply(Action::Move(Direction::Down));

    app.apply(Action::Confirm);

    assert_eq!(app.key_context(), KeyContext::PhrasePitch);
    assert!(pane_text(&app, layout::PHRASE, 0).starts_with("PHRASE 00"));
}

#[test]
fn a_song_without_a_note_still_has_instrument_1_for_its_voices_to_start_on() {
    let song = exported_song(one_phrase(&[note(12, 0, 0), note(14, 0, 0)]));

    assert_eq!(song.instruments.len(), 1);
    assert_eq!(song.instruments[0].gate_timer, 2);
}

fn played(instrument: u8, volume: u8, times: usize) -> Vec<(u8, u8)> {
    vec![(instrument, volume); times]
}

fn playing_64_pairs() -> Project {
    let mut pairs: Vec<(u8, u8)> = Vec::new();
    for instrument in 0..8 {
        for volume in 1..=7 {
            pairs.extend(played(instrument, volume, 3));
        }
    }
    for volume in [1, 3, 4, 5, 6, 7] {
        pairs.extend(played(8, volume, 3));
    }
    pairs.extend(played(9, 5, 1));
    pairs.extend(played(8, 2, 2));
    let steps: Vec<Step> = pairs
        .iter()
        .enumerate()
        .map(|(index, &(instrument, volume))| note(12 + (index % 2) as u8, instrument, volume))
        .collect();
    let phrases: Vec<(u8, &[Step])> = steps
        .chunks(32)
        .enumerate()
        .map(|(id, steps)| (id as u8, steps))
        .collect();
    let song: Vec<[Option<u8>; 4]> = phrases
        .iter()
        .map(|(id, _)| [Some(*id), None, None, None])
        .collect();
    let mut project = project_playing(&phrases, &song);
    for (id, steps) in &phrases {
        project
            .phrase_mut(PhraseId::new(*id))
            .set_length(steps.len() as i32);
    }
    for instrument in [8, 9] {
        project.set_custom_instrument(
            instrument,
            Some(CustomInstrument {
                name: None,
                sound: InstrumentSound::Waveform(WaveformInstrument::default()),
            }),
        );
    }
    project
}

#[test]
fn past_63_instruments_the_least_used_pair_plays_at_the_nearest_louder_volume_of_its_instrument() {
    let song = exported_song(playing_64_pairs());

    assert_eq!(song.instruments.len(), 63);
    let last_phrase = song.voice_patterns(0, 0)[5];
    let folded: Vec<u8> = last_phrase[27..29]
        .iter()
        .map(|row| sustain_of(&song, row))
        .collect();
    assert_eq!(folded, [0x6, 0x6]);
    assert_eq!(sustain_of(&song, &last_phrase[26]), 0xB);
}

#[test]
fn each_fold_is_a_loss_that_jumps_to_its_first_note_and_the_export_still_writes() {
    let mut app = exported_in_app(playing_64_pairs());

    assert!(
        status_line(&app).starts_with("! EXPORTED TO MUSIC.SNG: 6 LOSSES."),
        "{}",
        status_line(&app)
    );
    assert_eq!(
        log_items(&app),
        [
            "INSTRUMENT 1 TILTED SAW PLAYS AS SAW ENTER GO TO NOTE",
            "INSTRUMENT 5 ORGAN PLAYS AS TRIANGLE ENTER GO TO NOTE",
            "INSTRUMENT 7 PHASER PLAYS AS PULSE ENTER GO TO NOTE",
            "INSTRUMENT 8 IS A TRIANGLE PLACEHOLDER ENTER GO TO INSTRUMENT",
            "INSTRUMENT 9 IS A TRIANGLE PLACEHOLDER ENTER GO TO INSTRUMENT",
            "INSTRUMENT 8 AT VOLUME 2 PLAYS AT VOLUME 3 ENTER GO TO NOTE",
        ]
    );
    app.apply(Action::FocusNext);
    for _ in 0..6 {
        app.apply(Action::Move(Direction::Down));
    }

    app.apply(Action::Confirm);

    assert_eq!(app.key_context(), KeyContext::PhrasePitch);
    assert!(pane_text(&app, layout::PHRASE, 0).starts_with("PHRASE 05"));
}

#[test]
fn no_pattern_row_uses_a_command_for_volume() {
    let song = exported_song(playing_64_pairs());

    let commands: Vec<u8> = song
        .patterns
        .concat()
        .iter()
        .map(|row| row.command)
        .filter(|command| *command != 0)
        .collect();
    assert_eq!(commands, vec![TEMPO; commands.len()]);
}
