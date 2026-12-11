mod c64_support;
mod picotron_support;
mod support;

use c64_support::{GoatInstrument, GoatSong, exported_song};
use picotron_support::{note, project_playing};
use pikutracker_core::project::{
    CustomInstrument, Filters, InstrumentSound, PhraseId, Project, SfxInstrument, Step,
};

const BASS: u8 = 9;
const TABLE_JUMP: u8 = 0xFF;
const KEEP_FREQUENCY: u8 = 0x80;
const LAST_DELAY: u8 = 0x0F;
const FIRST_NOTE: u8 = 0x60;
const PITCH_OFFSET: u8 = 24;

const TRIANGLE: u8 = 0x11;
const SAW: u8 = 0x21;
const PULSE: u8 = 0x41;
const GATE_OFF_TRIANGLE: u8 = 0x10;

fn sfx_instrument(steps: &[Step], speed: u8, loop_start: u8, loop_end: u8) -> SfxInstrument {
    SfxInstrument {
        steps: steps.to_vec(),
        speed,
        filters: Filters::default(),
        loop_start,
        loop_end,
    }
}

fn playing(steps: &[Step], instrument: u8, sound: InstrumentSound) -> Project {
    let mut project = project_playing(&[(0, steps)], &[[Some(0), None, None, None]]);
    project
        .phrase_mut(PhraseId::new(0))
        .set_length(steps.len() as i32);
    project.set_custom_instrument(
        instrument,
        Some(CustomInstrument {
            name: Some("BASS".to_owned()),
            sound,
        }),
    );
    project
}

fn bass_playing(pitch: u8, sfx: SfxInstrument) -> GoatSong {
    exported_song(playing(
        &[note(pitch, BASS, 7)],
        BASS,
        InstrumentSound::Sfx(sfx),
    ))
}

fn first_instrument(song: &GoatSong) -> GoatInstrument {
    let played = song.voice_patterns(0, 0)[0][0].instrument;
    song.instruments[usize::from(played) - 1].clone()
}

fn note_index(pitch: u8) -> u8 {
    pitch + PITCH_OFFSET
}

fn played_ticks(
    song: &GoatSong,
    instrument: &GoatInstrument,
    pitch: u8,
    ticks: usize,
) -> Vec<(u8, u8)> {
    let rows = &song.wave_table.rows;
    let base = note_index(pitch);
    let mut wave = instrument.first_wave;
    let mut sounding = base;
    let mut pointer = usize::from(instrument.wave_pointer);
    let mut waited = 0;
    let mut played = vec![(wave, sounding)];
    while played.len() < ticks {
        if pointer > 0 {
            let (left, right) = rows[pointer - 1];
            let advances = if left <= LAST_DELAY {
                if waited == left {
                    waited = 0;
                    true
                } else {
                    waited += 1;
                    false
                }
            } else {
                wave = left;
                true
            };
            if advances {
                pointer += 1;
                if rows[pointer - 1].0 == TABLE_JUMP {
                    pointer = usize::from(rows[pointer - 1].1);
                }
                if right < KEEP_FREQUENCY {
                    sounding = base.wrapping_add(right) & 0x7F;
                } else if right > KEEP_FREQUENCY {
                    sounding = right & 0x7F;
                }
            }
        }
        played.push((wave, sounding));
    }
    played
}

#[test]
fn a_note_on_an_sfx_instrument_plays_its_steps_waveforms_and_pitches_relative_to_the_note_at_its_speed()
 {
    let song = bass_playing(
        30,
        sfx_instrument(&[note(24, 2, 7), note(28, 3, 7), note(19, 0, 7)], 3, 0, 0),
    );

    let played = played_ticks(&song, &first_instrument(&song), 30, 11);

    let first_frame = (first_instrument(&song).first_wave, note_index(30));
    assert_eq!(
        played,
        [
            first_frame,
            (SAW, note_index(30)),
            (SAW, note_index(30)),
            (PULSE, note_index(34)),
            (PULSE, note_index(34)),
            (PULSE, note_index(34)),
            (TRIANGLE, note_index(25)),
            (TRIANGLE, note_index(25)),
            (TRIANGLE, note_index(25)),
            (GATE_OFF_TRIANGLE, note_index(25)),
            (GATE_OFF_TRIANGLE, note_index(25)),
        ]
    );
    assert_eq!(
        song.voice_patterns(0, 0)[0][0].note,
        FIRST_NOTE + note_index(30)
    );
}
