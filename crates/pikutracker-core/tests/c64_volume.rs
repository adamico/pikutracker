mod c64_support;
mod picotron_support;
mod support;

use c64_support::{GoatSong, PatternRow, exported_song};
use picotron_support::{note, project_playing};
use pikutracker_core::project::{PhraseId, Project, Step};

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
fn a_song_without_a_note_still_has_instrument_1_for_its_voices_to_start_on() {
    let song = exported_song(one_phrase(&[note(12, 0, 0), note(14, 0, 0)]));

    assert_eq!(song.instruments.len(), 1);
    assert_eq!(song.instruments[0].gate_timer, 2);
}
