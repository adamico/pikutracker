mod c64_support;
mod picotron_support;
mod support;

use c64_support::{GoatInstrument, GoatSong, exported_song};
use picotron_support::{note, project_playing};
use pikutracker_core::project::{PhraseId, Project, Step};

const TABLE_JUMP: u8 = 0xFF;
const STOP: [(u8, u8); 1] = [(TABLE_JUMP, 0x00)];

fn one_phrase(steps: &[Step]) -> Project {
    let mut project = project_playing(&[(0, steps)], &[[Some(0), None, None, None]]);
    project
        .phrase_mut(PhraseId::new(0))
        .set_length(steps.len() as i32);
    project
}

fn played_on(instrument: u8) -> (GoatSong, GoatInstrument) {
    let song = exported_song(one_phrase(&[note(24, instrument, 7)]));
    let played = song.voice_patterns(0, 0)[0][0].instrument;
    let goat_instrument = song.instruments[usize::from(played) - 1].clone();
    (song, goat_instrument)
}

fn rows_from(rows: &[(u8, u8)], pointer: u8) -> Vec<(u8, u8)> {
    if pointer == 0 {
        return Vec::new();
    }
    let start = usize::from(pointer) - 1;
    let end = rows[start..]
        .iter()
        .position(|(left, _)| *left == TABLE_JUMP)
        .map_or(rows.len(), |jump| start + jump + 1);
    rows[start..end]
        .iter()
        .map(|&(left, right)| match (left, right) {
            (TABLE_JUMP, 0) => (left, 0),
            (TABLE_JUMP, target) => (left, target + 1 - pointer),
            row => row,
        })
        .collect()
}

type WaveAndPulse = (Vec<(u8, u8)>, Vec<(u8, u8)>);

fn tables_of(song: &GoatSong, played: &GoatInstrument) -> WaveAndPulse {
    (
        rows_from(&song.wave_table.rows, played.wave_pointer),
        rows_from(&song.pulse_table.rows, played.pulse_pointer),
    )
}

fn wave_and_pulse(instrument: u8) -> WaveAndPulse {
    let (song, played) = played_on(instrument);
    tables_of(&song, &played)
}

fn waveform(register: u8) -> Vec<(u8, u8)> {
    [(register, 0x00)].into_iter().chain(STOP).collect()
}

const TRIANGLE: u8 = 0x11;
const SAW: u8 = 0x21;
const PULSE: u8 = 0x41;
const NOISE: u8 = 0x81;

#[test]
fn triangle_plays_on_the_sid_triangle() {
    assert_eq!(wave_and_pulse(0), (waveform(TRIANGLE), vec![]));
}

#[test]
fn tilted_saw_plays_on_the_sid_saw() {
    assert_eq!(wave_and_pulse(1), (waveform(SAW), vec![]));
}

#[test]
fn saw_plays_on_the_sid_saw() {
    assert_eq!(wave_and_pulse(2), (waveform(SAW), vec![]));
}

#[test]
fn square_plays_on_the_sid_pulse_at_half_width() {
    assert_eq!(
        wave_and_pulse(3),
        (waveform(PULSE), vec![(0x88, 0x00), (TABLE_JUMP, 0x00)])
    );
}

#[test]
fn pulse_plays_on_the_sid_pulse_at_pico_8_width_of_5_sixteenths() {
    assert_eq!(
        wave_and_pulse(4),
        (waveform(PULSE), vec![(0x85, 0x00), (TABLE_JUMP, 0x00)])
    );
}

#[test]
fn organ_plays_on_the_sid_triangle() {
    assert_eq!(wave_and_pulse(5), (waveform(TRIANGLE), vec![]));
}

#[test]
fn noise_plays_on_the_sid_noise() {
    assert_eq!(wave_and_pulse(6), (waveform(NOISE), vec![]));
}

#[test]
fn phaser_plays_on_the_sid_pulse_sweeping_its_width_down_and_up_every_64_ticks() {
    assert_eq!(
        wave_and_pulse(7),
        (
            waveform(PULSE),
            vec![(0x88, 0x00), (0x20, 0xD0), (0x20, 0x30), (TABLE_JUMP, 0x02)]
        )
    );
}

#[test]
fn every_built_in_instrument_in_one_song_keeps_its_own_tables() {
    let steps: Vec<Step> = (0..8)
        .map(|instrument| note(24 + instrument, instrument, 7))
        .collect();
    let song = exported_song(one_phrase(&steps));

    let tables: Vec<WaveAndPulse> = song.voice_patterns(0, 0)[0][..8]
        .iter()
        .map(|row| tables_of(&song, &song.instruments[usize::from(row.instrument) - 1]))
        .collect();
    let expected: Vec<WaveAndPulse> = (0..8).map(wave_and_pulse).collect();
    assert_eq!(tables, expected);
}
