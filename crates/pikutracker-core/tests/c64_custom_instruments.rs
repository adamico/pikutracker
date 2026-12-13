mod c64_support;
mod picotron_support;
mod support;

use c64_support::{
    GoatInstrument, GoatSong, PatternRow, exported_in_app, exported_song, log_items,
};
use picotron_support::{note, project_playing};
use pikutracker_core::app::{Action, Direction};
use pikutracker_core::project::{
    CustomInstrument, Filters, InstrumentSound, PhraseId, Project, SfxInstrument, Step,
    WaveformInstrument,
};
use support::status_line;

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

fn held(wave: u8, pitch: u8, ticks: usize) -> Vec<(u8, u8)> {
    vec![(wave, note_index(pitch)); ticks]
}

fn first_frame_then(song: &GoatSong, pitch: u8, parts: &[Vec<(u8, u8)>]) -> Vec<(u8, u8)> {
    let mut expected = vec![(first_instrument(song).first_wave, note_index(pitch))];
    for part in parts {
        expected.extend(part);
    }
    expected
}

#[test]
fn a_loop_from_the_first_step_comes_round_with_every_step_at_its_speed() {
    let song = bass_playing(
        24,
        sfx_instrument(&[note(24, 2, 7), note(36, 0, 7), note(30, 0, 7)], 2, 0, 2),
    );

    let played = played_ticks(&song, &first_instrument(&song), 24, 10);

    let expected = first_frame_then(
        &song,
        24,
        &[
            held(SAW, 24, 1),
            held(TRIANGLE, 36, 2),
            held(SAW, 24, 2),
            held(TRIANGLE, 36, 2),
            held(SAW, 24, 2),
        ],
    );
    assert_eq!(played, expected);
}

#[test]
fn a_loop_from_a_later_step_comes_round_to_that_step() {
    let song = bass_playing(
        24,
        sfx_instrument(&[note(24, 2, 7), note(36, 0, 7), note(30, 0, 7)], 3, 1, 3),
    );

    let played = played_ticks(&song, &first_instrument(&song), 24, 15);

    let expected = first_frame_then(
        &song,
        24,
        &[
            held(SAW, 24, 2),
            held(TRIANGLE, 36, 3),
            held(TRIANGLE, 30, 3),
            held(TRIANGLE, 36, 3),
            held(TRIANGLE, 30, 3),
        ],
    );
    assert_eq!(played, expected);
}

#[test]
fn a_silent_step_gates_the_note_off_and_a_slow_speed_holds_each_step_for_its_ticks() {
    let song = bass_playing(
        24,
        sfx_instrument(&[note(24, 0, 7), note(24, 0, 0), note(26, 0, 7)], 40, 0, 0),
    );

    let played = played_ticks(&song, &first_instrument(&song), 24, 122);

    let expected = first_frame_then(
        &song,
        24,
        &[
            held(TRIANGLE, 24, 39),
            held(GATE_OFF_TRIANGLE, 24, 40),
            held(TRIANGLE, 26, 40),
            held(GATE_OFF_TRIANGLE, 26, 2),
        ],
    );
    assert_eq!(played, expected);
}

fn instrument_rows(song: &GoatSong) -> Vec<(u8, u8)> {
    let start = usize::from(first_instrument(song).wave_pointer) - 1;
    let rows = &song.wave_table.rows[start..];
    let stop = rows
        .iter()
        .position(|row| row.0 == TABLE_JUMP)
        .expect("a rebuilt instrument ends in a jump");
    rows[..=stop].to_vec()
}

#[test]
fn a_run_of_steps_playing_the_same_is_one_wavetable_row_held_for_the_whole_run() {
    let song = bass_playing(
        24,
        sfx_instrument(
            &[
                note(24, 0, 7),
                note(24, 0, 5),
                note(24, 0, 7),
                note(24, 0, 0),
                note(30, 0, 0),
                note(26, 0, 7),
            ],
            40,
            0,
            0,
        ),
    );

    assert_eq!(
        instrument_rows(&song),
        [
            (TRIANGLE, 0x00),
            (0x0F, KEEP_FREQUENCY),
            (0x0F, KEEP_FREQUENCY),
            (0x05, KEEP_FREQUENCY),
            (TRIANGLE, 0x00),
            (0x0F, KEEP_FREQUENCY),
            (0x0F, KEEP_FREQUENCY),
            (0x0F, KEEP_FREQUENCY),
            (0x0F, KEEP_FREQUENCY),
            (0x0E, KEEP_FREQUENCY),
            (GATE_OFF_TRIANGLE, KEEP_FREQUENCY),
            (0x0F, KEEP_FREQUENCY),
            (0x0F, KEEP_FREQUENCY),
            (0x0F, KEEP_FREQUENCY),
            (0x0F, KEEP_FREQUENCY),
            (0x0E, KEEP_FREQUENCY),
            (TRIANGLE, 0x02),
            (0x0F, KEEP_FREQUENCY),
            (0x0F, KEEP_FREQUENCY),
            (0x06, KEEP_FREQUENCY),
            (GATE_OFF_TRIANGLE, KEEP_FREQUENCY),
            (TABLE_JUMP, 0x00),
        ]
    );
    let played = played_ticks(&song, &first_instrument(&song), 24, 242);
    let expected = first_frame_then(
        &song,
        24,
        &[
            held(TRIANGLE, 24, 119),
            held(GATE_OFF_TRIANGLE, 24, 80),
            held(TRIANGLE, 26, 40),
            held(GATE_OFF_TRIANGLE, 26, 2),
        ],
    );
    assert_eq!(played, expected);
}

#[test]
fn a_loop_from_a_later_step_lands_on_it_though_the_step_before_plays_the_same() {
    let song = bass_playing(
        24,
        sfx_instrument(
            &[
                note(24, 2, 7),
                note(30, 0, 7),
                note(30, 0, 7),
                note(30, 0, 7),
                note(24, 2, 7),
            ],
            3,
            2,
            5,
        ),
    );

    let played = played_ticks(&song, &first_instrument(&song), 24, 24);

    let expected = first_frame_then(
        &song,
        24,
        &[
            held(SAW, 24, 2),
            held(TRIANGLE, 30, 3),
            held(TRIANGLE, 30, 6),
            held(SAW, 24, 3),
            held(TRIANGLE, 30, 6),
            held(SAW, 24, 3),
        ],
    );
    assert_eq!(played, expected);
    assert_eq!(instrument_rows(&song).len(), 9);
}

#[test]
fn an_sfx_instrument_on_the_pulse_sets_its_width_from_the_pulse_table() {
    let song = bass_playing(
        24,
        sfx_instrument(&[note(24, 3, 7), note(28, 3, 7)], 4, 0, 0),
    );

    let pointer = usize::from(first_instrument(&song).pulse_pointer);
    assert_eq!(
        song.pulse_table.rows[pointer - 1..pointer + 1],
        [(0x88, 0x00), (TABLE_JUMP, 0x00)]
    );
}

#[test]
fn an_sfx_instrument_holds_at_the_note_volume_times_its_steps_volume() {
    let quiet_steps = sfx_instrument(&[note(24, 0, 5), note(26, 0, 5)], 4, 0, 0);
    let song = exported_song(playing(
        &[note(24, BASS, 7), note(26, BASS, 3)],
        BASS,
        InstrumentSound::Sfx(quiet_steps),
    ));

    let sustains: Vec<u8> = song.voice_patterns(0, 0)[0][..2]
        .iter()
        .map(|row| song.instruments[usize::from(row.instrument) - 1].sustain_release >> 4)
        .collect();
    assert_eq!(sustains, [0xB, 0x5]);
}

#[test]
fn an_sfx_instrument_is_named_after_its_custom_instrument() {
    let song = bass_playing(24, sfx_instrument(&[note(24, 0, 7)], 4, 0, 0));

    assert_eq!(first_instrument(&song).name, "BASS");
}

#[test]
fn a_fully_carried_sfx_instrument_is_no_loss() {
    let app = exported_in_app(playing(
        &[note(24, BASS, 7)],
        BASS,
        InstrumentSound::Sfx(sfx_instrument(
            &[
                note(24, 2, 7),
                note(28, 3, 7),
                Step::new(30, 0, 0, 2).unwrap(),
            ],
            4,
            0,
            0,
        )),
    ));

    assert!(
        status_line(&app).starts_with("EXPORTED TO MUSIC.SNG."),
        "{}",
        status_line(&app)
    );
}

fn lossy_bass() -> Project {
    let mut sfx = sfx_instrument(
        &[
            Step::new(24, 3, 7, 2).unwrap(),
            note(26, 5, 5),
            note(28, 4, 7),
            Step::new(30, 0, 0, 1).unwrap(),
        ],
        4,
        0,
        0,
    );
    sfx.filters.set_noiz(true);
    playing(
        &[note(12, 0, 7), note(24, BASS, 7)],
        BASS,
        InstrumentSound::Sfx(sfx),
    )
}

#[test]
fn what_the_rebuild_leaves_out_of_an_sfx_instrument_is_one_loss_naming_each_part() {
    let app = exported_in_app(lossy_bass());

    assert_eq!(
        log_items(&app),
        [
            "INSTRUMENT 9 BASS LOSES VIBRATO, ORGAN AS TRIANGLE, VOLUMES, PULSE WIDTHS, NOIZ ENTER GO TO INSTRUMENT"
        ]
    );
}

#[test]
fn enter_on_an_sfx_instrument_loss_opens_the_instrument() {
    let mut app = exported_in_app(lossy_bass());
    app.apply(Action::FocusNext);
    app.apply(Action::Move(Direction::Down));

    app.apply(Action::Confirm);

    let grid = app.grid().text_dump();
    assert!(grid.starts_with("INSTRUMENT 9"), "{grid}");
}

fn playing_a_waveform_instrument() -> Project {
    playing(
        &[note(30, BASS, 7)],
        BASS,
        InstrumentSound::Waveform(WaveformInstrument::default()),
    )
}

#[test]
fn a_waveform_instrument_plays_as_a_triangle_named_after_it() {
    let song = exported_song(playing_a_waveform_instrument());

    let played = first_instrument(&song);
    let pointer = usize::from(played.wave_pointer);
    assert_eq!(
        song.wave_table.rows[pointer - 1..pointer + 1],
        [(TRIANGLE, 0x00), (TABLE_JUMP, 0x00)]
    );
    assert_eq!(played.pulse_pointer, 0);
    assert_eq!(played.name, "BASS");
}

#[test]
fn a_waveform_instrument_is_a_loss_as_a_triangle_placeholder() {
    let app = exported_in_app(playing_a_waveform_instrument());

    assert!(
        status_line(&app).starts_with("! EXPORTED TO MUSIC.SNG: 1 LOSS."),
        "{}",
        status_line(&app)
    );
    assert_eq!(
        log_items(&app),
        ["INSTRUMENT 9 BASS IS A TRIANGLE PLACEHOLDER ENTER GO TO INSTRUMENT"]
    );
}

fn volume_pairs() -> Vec<(u8, u8)> {
    let mut pairs: Vec<(u8, u8)> = Vec::new();
    for instrument in (0..8).chain([BASS]) {
        for volume in 1..=7 {
            let times = if (instrument, volume) == (BASS, 2) {
                1
            } else {
                2
            };
            pairs.extend(std::iter::repeat_n((instrument, volume), times));
        }
    }
    pairs.extend([(8, 7), (8, 7)]);
    pairs
}

fn every_volume_beside_two_sfx_instruments() -> Project {
    let pairs = volume_pairs();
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
    for (instrument, pitch) in [(8, 24), (BASS, 36)] {
        project.set_custom_instrument(
            instrument,
            Some(CustomInstrument {
                name: None,
                sound: InstrumentSound::Sfx(sfx_instrument(&[note(pitch, 2, 7)], 4, 0, 0)),
            }),
        );
    }
    project
}

#[test]
fn custom_instruments_share_the_63_instruments_with_every_volume_and_fold_the_same_way() {
    let project = every_volume_beside_two_sfx_instruments();
    let song = exported_song(project.clone());

    assert_eq!(song.instruments.len(), 63);
    let rows: Vec<PatternRow> = song.voice_patterns(0, 0).concat();
    let wave_pointers = |instrument: u8| -> Vec<u8> {
        let mut pointers: Vec<u8> = rows
            .iter()
            .zip(volume_pairs())
            .filter(|(_, (played, _))| *played == instrument)
            .map(|(row, _)| song.instruments[usize::from(row.instrument) - 1].wave_pointer)
            .collect();
        pointers.dedup();
        pointers
    };
    assert_eq!(wave_pointers(BASS).len(), 1);
    assert_eq!(wave_pointers(8).len(), 1);
    assert_ne!(wave_pointers(BASS), wave_pointers(8));
    assert_eq!(
        log_items(&exported_in_app(project)),
        [
            "INSTRUMENT 1 TILTED SAW PLAYS AS SAW ENTER GO TO NOTE",
            "INSTRUMENT 5 ORGAN PLAYS AS TRIANGLE ENTER GO TO NOTE",
            "INSTRUMENT 7 PHASER PLAYS AS PULSE ENTER GO TO NOTE",
            "INSTRUMENT 9 AT VOLUME 2 PLAYS AT VOLUME 3 ENTER GO TO NOTE",
        ]
    );
}

const LEAD: u8 = 8;

fn a_long_bass_beside_a_shorter_lead() -> Project {
    let long: Vec<Step> = (0..32).map(|index| note(24 + index % 12, 0, 7)).collect();
    let short: Vec<Step> = (0..8).map(|index| note(24 + index, 0, 7)).collect();
    let mut project = playing(
        &[note(24, LEAD, 7), note(26, BASS, 7)],
        BASS,
        InstrumentSound::Sfx(sfx_instrument(&long, 255, 0, 0)),
    );
    project.set_custom_instrument(
        LEAD,
        Some(CustomInstrument {
            name: Some("LEAD".to_owned()),
            sound: InstrumentSound::Sfx(sfx_instrument(&short, 255, 0, 0)),
        }),
    );
    project
}

#[test]
fn past_255_wavetable_rows_the_custom_instrument_with_the_most_rows_plays_as_a_triangle_placeholder()
 {
    let project = a_long_bass_beside_a_shorter_lead();
    let song = exported_song(project.clone());

    assert!(song.wave_table.rows.len() <= 255);
    let placeholder = song
        .instruments
        .iter()
        .find(|instrument| instrument.name == "BASS")
        .expect("the bass has an instrument");
    let pointer = usize::from(placeholder.wave_pointer);
    assert_eq!(
        song.wave_table.rows[pointer - 1..pointer + 1],
        [(TRIANGLE, 0x00), (TABLE_JUMP, 0x00)]
    );
    let lead = first_instrument(&song);
    assert_eq!(instrument_rows(&song).len(), 8 * 17 + 2);
    assert_eq!(lead.name, "LEAD");
    let app = exported_in_app(project);
    assert!(
        status_line(&app).starts_with("! EXPORTED TO MUSIC.SNG: 1 LOSS."),
        "{}",
        status_line(&app)
    );
    assert_eq!(
        log_items(&app),
        ["INSTRUMENT 9 BASS IS A TRIANGLE PLACEHOLDER ENTER GO TO INSTRUMENT"]
    );
}

#[test]
fn a_fade_out_on_an_sfx_instrument_note_gates_off_after_its_first_row_while_its_steps_go_on() {
    let song = exported_song(playing(
        &[Step::new(30, BASS, 7, 5).unwrap()],
        BASS,
        InstrumentSound::Sfx(sfx_instrument(&[note(24, 2, 7), note(28, 0, 7)], 3, 0, 0)),
    ));

    let played = played_ticks(&song, &first_instrument(&song), 30, 7);

    let expected = first_frame_then(
        &song,
        30,
        &[held(SAW, 30, 2), held(GATE_OFF_TRIANGLE, 34, 4)],
    );
    assert_eq!(played, expected);
    assert_eq!(first_instrument(&song).sustain_release & 0x0F, 4);
}
