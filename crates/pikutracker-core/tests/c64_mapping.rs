mod c64_support;
mod picotron_support;
mod support;

use c64_support::{
    EditorInfo, GoatInstrument, GoatTable, KEYOFF, REST, TEMPO, THIS_VOICE_ONLY, exported_song, row,
};
use picotron_support::{note, project_playing};
use pikutracker_core::project::{PhraseId, Project, Step};

fn silent() -> Step {
    note(0, 0, 0)
}

fn at_speed(mut project: Project, ids: &[u8], speed: i32) -> Project {
    for &id in ids {
        project.phrase_mut(PhraseId::new(id)).set_speed(speed);
    }
    project
}

fn sized(mut project: Project, ids: &[u8], length: i32) -> Project {
    for &id in ids {
        project.phrase_mut(PhraseId::new(id)).set_length(length);
    }
    project
}

#[test]
fn the_song_is_a_gts5_file_with_one_subtune_of_3_voices_at_ntsc_twice_a_frame_on_a_6581() {
    let song = exported_song(project_playing(
        &[(0, &[note(12, 0, 5)])],
        &[[Some(0), None, None, None]],
    ));

    assert_eq!(song.subtunes.len(), 1);
    assert_eq!((song.author.as_str(), song.copyright.as_str()), ("", ""));
    assert_eq!(
        song.editor_info,
        Some(EditorInfo {
            fine_vibrato: 0,
            optimize_pulse: 1,
            optimize_realtime: 1,
            ntsc: 1,
            sid_model: 0,
            hard_restart_adsr: 0x0F00,
            multiplier: 2,
            sid_voices: 3,
            stereo_mode: 0,
        })
    );
    assert_eq!(song.rest_is_keyoff, Some(0));
    assert_eq!(song.pans, None);
    assert_eq!(song.filter_table, GoatTable::default());
}

#[test]
fn every_note_plays_a_triangle_instrument_held_at_its_sustain_level() {
    let song = exported_song(project_playing(
        &[(0, &[note(12, 3, 2), note(14, 6, 7)])],
        &[[Some(0), None, None, None]],
    ));

    let triangle = |sustain_release| GoatInstrument {
        attack_decay: 0x00,
        sustain_release,
        wave_pointer: 1,
        pulse_pointer: 0,
        filter_pointer: 0,
        vibrato_parameter: 0,
        vibrato_delay: 0,
        gate_timer: 2,
        first_wave: 0x09,
        name: String::new(),
    };
    assert_eq!(song.instruments, [triangle(0x40), triangle(0xF0)]);
    assert_eq!(song.wave_table.rows, [(0x11, 0x00), (0xFF, 0x00)]);
    let rows = &song.voice_patterns(0, 0)[0];
    assert_eq!((rows[0].instrument, rows[1].instrument), (1, 2));
}

#[test]
fn a_pitch_is_written_24_notes_up_so_its_frequency_is_kept() {
    let song = exported_song(sized(
        project_playing(
            &[(0, &[note(0, 0, 5), note(33, 0, 5), note(63, 0, 5)])],
            &[[Some(0), None, None, None]],
        ),
        &[0],
        3,
    ));

    let notes: Vec<u8> = song.voice_patterns(0, 0)[0]
        .iter()
        .map(|row| row.note)
        .collect();
    assert_eq!(notes, [0x78, 0x99, 0xB7]);
}

#[test]
fn a_speed_is_the_same_tempo_for_that_voice_only_on_its_first_row() {
    let song = exported_song(sized(
        at_speed(
            project_playing(
                &[(0, &[note(12, 0, 5), note(14, 0, 5)])],
                &[[Some(0), None, None, None]],
            ),
            &[0],
            12,
        ),
        &[0],
        2,
    ));

    assert_eq!(
        song.voice_patterns(0, 0)[0],
        [
            row(0x84, 1, TEMPO, THIS_VOICE_ONLY | 12),
            row(0x86, 1, 0, 0)
        ]
    );
}

#[test]
fn a_silent_step_silences_its_voice_and_the_steps_after_it_rest() {
    let song = exported_song(sized(
        project_playing(
            &[(0, &[note(12, 0, 5), silent(), silent(), note(12, 0, 5)])],
            &[[Some(0), None, None, None]],
        ),
        &[0],
        4,
    ));

    let notes: Vec<u8> = song.voice_patterns(0, 0)[0]
        .iter()
        .map(|row| row.note)
        .collect();
    assert_eq!(notes, [0x84, KEYOFF, REST, 0x84]);
}

#[test]
fn a_held_note_rests_instead_of_playing_again() {
    let song = exported_song(sized(
        project_playing(
            &[(
                0,
                &[
                    note(12, 0, 5),
                    note(12, 0, 3),
                    note(12, 0, 7),
                    note(14, 0, 5),
                ],
            )],
            &[[Some(0), None, None, None]],
        ),
        &[0],
        4,
    ));

    assert_eq!(
        song.voice_patterns(0, 0)[0][1..],
        [row(REST, 0, 0, 0), row(REST, 0, 0, 0), row(0x86, 1, 0, 0)]
    );
}

#[test]
fn a_chain_row_starting_on_a_silent_step_silences_its_voice() {
    let song = exported_song(sized(
        project_playing(
            &[(0, &[silent(), note(12, 0, 5)])],
            &[[Some(0), None, None, None]],
        ),
        &[0],
        2,
    ));

    assert_eq!(song.voice_patterns(0, 0)[0][0].note, KEYOFF);
}

#[test]
fn each_sfx_becomes_one_pattern_and_each_cart_pattern_one_step_on_every_voice() {
    let song = exported_song(sized(
        project_playing(
            &[
                (0, &[note(12, 0, 5), note(14, 0, 5)]),
                (1, &[note(24, 0, 5), note(26, 0, 5)]),
                (2, &[note(36, 0, 5), note(38, 0, 5)]),
            ],
            &[
                [Some(0), Some(1), None, Some(2)],
                [Some(1), None, Some(0), None],
            ],
        ),
        &[0, 1, 2],
        2,
    ));

    let [first, second, third] = &song.subtunes[0];
    assert_eq!(first.entries.len(), 2);
    assert_eq!(first.restart, 0);
    let voice_notes = |voice: usize| -> Vec<Vec<u8>> {
        song.voice_patterns(0, voice)
            .iter()
            .map(|rows| rows.iter().map(|row| row.note).collect())
            .collect()
    };
    assert_eq!(voice_notes(0), [[0x84, 0x86], [0x90, 0x92]]);
    assert_eq!(voice_notes(1), [[0x90, 0x92], [KEYOFF, REST]]);
    assert_eq!(voice_notes(2), [[KEYOFF, REST], [0x84, 0x86]]);
    assert_eq!(first.entries[0], third.entries[1]);
    assert_eq!(first.entries[1], second.entries[0]);
    assert_eq!(second.entries[1], third.entries[0]);
    assert_eq!(song.patterns.len(), 3);
}
