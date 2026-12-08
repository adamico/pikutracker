mod picotron_support;

use picotron_support::{MUSIC_FILE, exported, mark, music_image, note, project_playing};
use pikutracker_core::picotron_cart::{MusicImage, PicotronRow, PicotronTrack};
use pikutracker_core::project::{ChainEntry, ChainId, PhraseId, Project, SongRowMarks, Step};

const UNSET: u8 = 0xFF;

fn effect(pitch: u8, effect: u8) -> Step {
    Step::new(pitch, 0, 5, effect).unwrap()
}

fn row(pitch: u8, instrument: u8, volume: u8, effect: u8) -> PicotronRow {
    PicotronRow {
        pitch,
        instrument,
        volume,
        effect,
        parameter: 0,
    }
}

fn one_phrase(steps: &[Step], length: i32) -> Project {
    let mut project = project_playing(&[(0, steps)], &[[Some(0), None, None, None]]);
    project.phrase_mut(PhraseId::new(0)).set_length(length);
    project
}

fn image(project: Project) -> MusicImage {
    music_image(&exported(project), MUSIC_FILE)
}

#[test]
fn effects_1_to_7_become_picotrons_effect_letters_with_parameter_0() {
    let steps: Vec<Step> = (1..=7).map(|number| effect(12 + number, number)).collect();

    let track = image(one_phrase(&steps, 7)).track(0);

    let letters = *b"sv-<>ab";
    let expected: Vec<PicotronRow> = (37..)
        .zip(letters)
        .map(|(pitch, letter)| row(pitch, 0, 40, letter))
        .collect();
    assert_eq!(track.rows[..7], expected);
}

#[test]
fn a_silent_step_becomes_volume_0_with_pitch_and_instrument_unset() {
    let silent_with_a_pitch = Step::new(20, 3, 0, 2).unwrap();
    let steps = [note(12, 1, 5), silent_with_a_pitch, Step::default()];

    let track = image(one_phrase(&steps, 3)).track(0);

    assert_eq!(
        track.rows[..3],
        [
            row(36, 1, 40, 0),
            row(UNSET, UNSET, 0, 0),
            row(UNSET, UNSET, 0, 0)
        ]
    );
}

#[test]
fn a_held_note_sets_only_its_volume_and_effect_so_it_does_not_retrigger() {
    let steps = [
        note(12, 1, 5),
        note(12, 1, 3),
        Step::new(12, 1, 4, 2).unwrap(),
        note(12, 2, 4),
        note(14, 2, 4),
    ];

    let track = image(one_phrase(&steps, 5)).track(0);

    assert_eq!(
        track.rows[..5],
        [
            row(36, 1, 40, 0),
            row(UNSET, UNSET, 24, 0),
            row(UNSET, UNSET, 32, b'v'),
            row(36, 2, 32, 0),
            row(38, 2, 32, 0),
        ]
    );
}

fn looping_beside_a_longer_phrase(steps: &[Step], start: i32, end: i32) -> PicotronTrack {
    let mut project = project_playing(
        &[(0, &[note(30, 0, 5)]), (1, steps)],
        &[[Some(0), Some(1), None, None]],
    );
    project.phrase_mut(PhraseId::new(0)).set_length(16);
    project.phrase_mut(PhraseId::new(1)).set_loop(start, end);
    image(project).track(1)
}

#[test]
fn a_phrase_loop_becomes_a_track_loop_that_ends_the_track() {
    let steps = [
        note(10, 0, 5),
        note(12, 0, 5),
        note(12, 0, 5),
        note(14, 0, 5),
        note(15, 0, 5),
        note(17, 0, 5),
        note(19, 0, 5),
    ];
    let track = looping_beside_a_longer_phrase(&steps, 2, 6);

    assert_eq!(
        (track.row_count, track.loop_start, track.loop_end),
        (64, 2, 6)
    );
    assert_eq!(track.played_length(), 6);
    assert_eq!(track.rows[2], row(36, 0, 40, 0));
    assert_eq!(track.rows[5], row(41, 0, 40, 0));
    assert_eq!(track.rows[6], PicotronRow::BLANK);
}

#[test]
fn a_note_held_into_a_loop_start_is_held_only_when_the_loop_end_holds_it_too() {
    let held = [note(12, 0, 5), note(12, 0, 5), note(12, 0, 5)];
    let track = looping_beside_a_longer_phrase(&held, 1, 3);
    assert_eq!(track.rows[1], row(UNSET, UNSET, 40, 0));

    let wrapping_from_another_pitch = [note(12, 0, 5), note(12, 0, 5), note(14, 0, 5)];
    let track = looping_beside_a_longer_phrase(&wrapping_from_another_pitch, 1, 3);
    assert_eq!(track.rows[1], row(36, 0, 40, 0));
}

fn shorter_phrase_left_of_the_longest(shorter: (i32, i32), longest: (i32, i32)) -> MusicImage {
    let mut project = project_playing(
        &[(0, &[note(12, 0, 5)]), (1, &[note(24, 0, 5)])],
        &[[Some(0), Some(1), None, None]],
    );
    for (id, (length, speed)) in [(0, shorter), (1, longest)] {
        let phrase = project.phrase_mut(PhraseId::new(id));
        phrase.set_length(length);
        phrase.set_speed(speed);
    }
    image(project)
}

#[test]
fn a_shorter_phrase_left_of_the_longest_loops_on_a_silent_row_so_the_chain_row_keeps_its_length() {
    let image = shorter_phrase_left_of_the_longest((8, 16), (16, 16));

    let shorter = image.track(0);
    assert_eq!(
        (
            shorter.played_length(),
            shorter.loop_start,
            shorter.loop_end
        ),
        (9, 8, 9)
    );
    assert_eq!(shorter.rows[8], row(UNSET, UNSET, 0, 0));
    let longest = image.track(1);
    assert_eq!(
        (
            longest.played_length(),
            longest.loop_start,
            longest.loop_end
        ),
        (16, 16, 0)
    );
    assert_eq!(image.pattern(0).tracks[..2], [0, 1]);
}

#[test]
fn a_full_length_phrase_left_of_a_slower_one_loops_on_a_silent_row_past_its_last_step() {
    let image = shorter_phrase_left_of_the_longest((32, 4), (32, 8));

    let shorter = image.track(0);
    assert_eq!(
        (
            shorter.played_length(),
            shorter.loop_start,
            shorter.loop_end
        ),
        (33, 32, 33)
    );
    assert_eq!(shorter.rows[32], row(UNSET, UNSET, 0, 0));
    let longest = image.track(1);
    assert_eq!(
        (
            longest.played_length(),
            longest.loop_start,
            longest.loop_end
        ),
        (32, 32, 0)
    );
}

#[test]
fn chain_transposes_are_applied_to_the_exported_pitches() {
    let mut project = one_phrase(&[note(12, 0, 5)], 4);
    let chain = project.chain_mut(ChainId::new(0));
    chain.entry_mut(0).as_mut().unwrap().set_transpose(5);
    let mut lowered = ChainEntry::new(PhraseId::new(0));
    lowered.set_transpose(-3);
    *chain.entry_mut(1) = Some(lowered);

    let image = image(project);

    assert_eq!(image.track(0).rows[0], row(41, 0, 40, 0));
    assert_eq!(image.track(1).rows[0], row(33, 0, 40, 0));
    assert_eq!(image.pattern(1).tracks[0], 1);
}

fn marked(song_rows: usize, marks: &[(usize, SongRowMarks)]) -> MusicImage {
    let mut project = project_playing(
        &[(0, &[note(12, 0, 5)])],
        &vec![[Some(0), None, None, None]; song_rows],
    );
    project.phrase_mut(PhraseId::new(0)).set_length(4);
    for &(row, row_marks) in marks {
        mark(&mut project, row, row_marks);
    }
    image(project)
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
fn loop_start_and_loop_back_marks_become_flow_bits_0x1_and_0x2() {
    let image = marked(3, &[(0, LOOP_START), (2, LOOP_BACK)]);

    let flows: Vec<u8> = (0..3).map(|index| image.pattern(index).flow).collect();
    assert_eq!(flows, [0x1, 0x0, 0x2]);
}

#[test]
fn a_stop_mark_becomes_flow_bit_0x4() {
    let image = marked(2, &[(1, STOP)]);

    assert_eq!([image.pattern(0).flow, image.pattern(1).flow], [0x0, 0x4]);
}

#[test]
fn a_song_row_with_both_loop_marks_sets_both_bits() {
    let both = SongRowMarks {
        loop_start: true,
        loop_back: true,
        stop: false,
    };

    assert_eq!(marked(1, &[(0, both)]).pattern(0).flow, 0x3);
}

#[test]
fn a_song_row_of_several_chain_rows_starts_its_loop_on_the_first_and_loops_back_on_the_last() {
    let mut project = project_playing(&[(0, &[note(12, 0, 5)])], &[[Some(0), None, None, None]]);
    project.phrase_mut(PhraseId::new(0)).set_length(4);
    *project.chain_mut(ChainId::new(0)).entry_mut(1) = Some(ChainEntry::new(PhraseId::new(0)));
    mark(
        &mut project,
        0,
        SongRowMarks {
            loop_start: true,
            loop_back: true,
            stop: false,
        },
    );

    let image = image(project);

    assert_eq!([image.pattern(0).flow, image.pattern(1).flow], [0x1, 0x2]);
}

#[test]
fn an_empty_chain_entry_leaves_its_channel_off() {
    let mut project = project_playing(
        &[(0, &[note(12, 0, 5)]), (1, &[note(24, 0, 5)])],
        &[[Some(0), Some(1), None, None]],
    );
    project.phrase_mut(PhraseId::new(0)).set_length(4);
    project.phrase_mut(PhraseId::new(1)).set_length(4);
    *project.chain_mut(ChainId::new(0)).entry_mut(1) = Some(ChainEntry::new(PhraseId::new(0)));
    *project.chain_mut(ChainId::new(1)).entry_mut(2) = Some(ChainEntry::new(PhraseId::new(1)));

    let image = image(project);

    let masks: Vec<u8> = (0..3)
        .map(|index| image.pattern(index).channel_mask)
        .collect();
    assert_eq!(masks, [0b11, 0b01, 0b10]);
}

#[test]
fn each_phrase_keeps_its_speed() {
    let mut project = one_phrase(&[note(12, 0, 5)], 4);
    project.phrase_mut(PhraseId::new(0)).set_speed(29);

    assert_eq!(image(project).track(0).speed, 29);
}

#[test]
fn a_note_after_a_silent_step_retriggers_even_at_the_same_pitch() {
    let steps = [note(12, 1, 5), Step::default(), note(12, 1, 5)];

    let track = image(one_phrase(&steps, 3)).track(0);

    assert_eq!(track.rows[2], row(36, 1, 40, 0));
}

const NOISE: u8 = 6;

fn volumes(steps: &[Step]) -> Vec<u8> {
    let track = image(one_phrase(steps, steps.len() as i32)).track(0);
    track.rows[..steps.len()]
        .iter()
        .map(|row| row.volume)
        .collect()
}

#[test]
fn noise_notes_below_c4_are_written_quieter_as_pico8s_noise_is() {
    let pico8_noise_loudness = [4610.0, 5290.0, 6179.0, 7428.0];
    let steps: Vec<Step> = [12, 24, 36, 48]
        .into_iter()
        .map(|pitch| note(pitch, NOISE, 5))
        .collect();

    let volumes = volumes(&steps);

    for (volume, loudness) in volumes.iter().zip(pico8_noise_loudness) {
        let expected = 40.0 * loudness / pico8_noise_loudness[3];
        assert!((f64::from(*volume) - expected).abs() <= 1.0, "{volumes:?}");
    }
    assert_eq!(volumes[3], 40);
}

#[test]
fn noise_notes_above_c4_are_written_louder_up_to_picotrons_loudest_volume() {
    let volumes = volumes(&[note(60, NOISE, 5), note(63, NOISE, 7)]);

    assert!(volumes[0] > 40, "{volumes:?}");
    assert_eq!(volumes[1], 0x40);
}

#[test]
fn only_built_in_noise_notes_change_volume_with_pitch() {
    let custom_noise = 8 + NOISE;

    let volumes = volumes(&[note(12, 0, 5), note(12, custom_noise, 5)]);

    assert_eq!(volumes, [40, 40]);
}
