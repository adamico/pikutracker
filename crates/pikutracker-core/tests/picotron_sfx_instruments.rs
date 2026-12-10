mod picotron_support;

use picotron_support::envelope_playback::{
    heard_oscillators, heard_volume, played_tables, played_ticks,
};
use picotron_support::{
    MUSIC_FILE, exported, music_image, new_picotron_cart, note, played_rows, playing_patterns,
    playing_tracks, plays, project_playing,
};
use pikutracker_core::cart::Cart;
use pikutracker_core::cart_import::import;
use pikutracker_core::picotron_cart::{
    MusicImage, PicotronEnvelope, PicotronInstrument, PicotronKnob, PicotronRow,
};
use pikutracker_core::picotron_export::{InstrumentLoss, PicotronLoss, export, music_file_path};
use pikutracker_core::project::{
    ChainEntry, ChainId, CustomInstrument, Filters, InstrumentSound, PhraseId, Project,
    SfxInstrument, Step,
};

const ROOT: usize = 0;
const OSCILLATOR: usize = 1;
const BASS: u8 = 9;
const SQUARE: u8 = 3;
const EXACT_SHAPES: u8 = 6;
const FULL_STEP_VOLUME: u8 = 7;
const ONE_LEVEL: f32 = 1.0 / 255.0;
const FADE_IN: u8 = 4;
const FADE_OUT: u8 = 5;

fn sfx_instrument(steps: &[Step], speed: u8, loop_start: u8, loop_end: u8) -> SfxInstrument {
    SfxInstrument {
        steps: steps.to_vec(),
        speed,
        filters: Filters::default(),
        loop_start,
        loop_end,
    }
}

fn playing_bass(sfx: SfxInstrument) -> Project {
    let mut project = project_playing(
        &[(0, &[note(24, BASS, FULL_STEP_VOLUME)])],
        &[[Some(0), None, None, None]],
    );
    project.set_custom_instrument(
        BASS,
        Some(CustomInstrument {
            name: Some("BASS".to_owned()),
            sound: InstrumentSound::Sfx(sfx),
        }),
    );
    project
}

fn exported_image(project: Project) -> MusicImage {
    music_image(&exported(project), MUSIC_FILE)
}

fn root_levels(instrument: &PicotronInstrument, ticks: usize) -> Vec<f32> {
    let parameter = instrument.parameter(ROOT, PicotronKnob::Vol);
    let envelope = instrument.envelope(usize::from(parameter.envelope_index));
    if envelope.kind == PicotronEnvelope::DATA {
        played_ticks(instrument, ROOT, ticks)
            .iter()
            .map(|tick| tick.volume / f32::from(parameter.value))
            .collect()
    } else {
        vec![1.0; ticks]
    }
}

fn heard(image: &MusicImage, instrument: u8, ticks: usize) -> Vec<(f32, f32)> {
    let built_in = image.instrument(usize::from(SQUARE));
    let full = played_ticks(&built_in, OSCILLATOR, 1)[0].volume;
    let rebuilt = image.instrument(usize::from(instrument));
    root_levels(&rebuilt, ticks)
        .iter()
        .zip(played_ticks(&rebuilt, OSCILLATOR, ticks))
        .map(|(root, tick)| {
            let volume = root * tick.volume / full;
            if volume == 0.0 {
                (0.0, 0.0)
            } else {
                (tick.semitones, volume)
            }
        })
        .collect()
}

fn assert_heard(actual: &[(f32, f32)], expected: &[(f32, f32)]) {
    assert_eq!(actual.len(), expected.len());
    for (tick, (actual, expected)) in actual.iter().zip(expected).enumerate() {
        assert_eq!(actual.0, expected.0, "semitones at tick {tick}: {actual:?}");
        assert!(
            (actual.1 - expected.1).abs() <= ONE_LEVEL,
            "volume at tick {tick}: {actual:?} against {expected:?}"
        );
    }
}

fn repeated(each: &[(f32, f32)], ticks: usize) -> Vec<(f32, f32)> {
    each.iter()
        .flat_map(|&played| std::iter::repeat_n(played, ticks))
        .collect()
}

#[test]
fn a_single_shape_sfx_instrument_plays_its_notes_offsets_and_volumes_at_its_speed_then_falls_silent()
 {
    let sfx = sfx_instrument(
        &[
            note(24, SQUARE, 7),
            note(31, SQUARE, 5),
            note(12, SQUARE, 2),
        ],
        3,
        0,
        0,
    );

    let image = exported_image(playing_bass(sfx));

    assert_heard(
        &heard(&image, BASS, 15),
        &repeated(
            &[
                (0.0, 1.0),
                (7.0, 5.0 / 7.0),
                (-12.0, 2.0 / 7.0),
                (0.0, 0.0),
                (0.0, 0.0),
            ],
            3,
        ),
    );
}

#[test]
fn a_looping_sfx_instrument_repeats_its_loop_while_the_step_is_held() {
    let sfx = sfx_instrument(
        &[
            note(24, SQUARE, 7),
            note(28, SQUARE, 6),
            note(31, SQUARE, 4),
            note(48, SQUARE, 7),
        ],
        2,
        1,
        3,
    );

    let image = exported_image(playing_bass(sfx));

    assert_heard(
        &heard(&image, BASS, 14),
        &repeated(
            &[
                (0.0, 1.0),
                (4.0, 6.0 / 7.0),
                (7.0, 4.0 / 7.0),
                (4.0, 6.0 / 7.0),
                (7.0, 4.0 / 7.0),
                (4.0, 6.0 / 7.0),
                (7.0, 4.0 / 7.0),
            ],
            2,
        ),
    );
}

#[test]
fn an_sfx_instrument_at_speed_0_steps_every_tick_as_the_synth_plays_it() {
    let sfx = sfx_instrument(
        &[
            note(24, SQUARE, 7),
            note(36, SQUARE, 7),
            note(19, SQUARE, 7),
        ],
        0,
        0,
        0,
    );

    let image = exported_image(playing_bass(sfx));

    assert_heard(
        &heard(&image, BASS, 4),
        &[(0.0, 1.0), (12.0, 1.0), (-5.0, 1.0), (0.0, 0.0)],
    );
}

#[test]
fn the_played_steps_volume_scales_the_rebuilt_instrument_as_the_synth_scales_it() {
    let mut project = playing_bass(sfx_instrument(&[note(24, SQUARE, 6)], 1, 0, 0));
    let phrase = project.phrase_mut(PhraseId::new(0));
    *phrase.step_mut(0) = note(24, BASS, 7);
    *phrase.step_mut(1) = note(26, BASS, 3);

    let image = exported_image(project);

    let tick = played_ticks(&image.instrument(usize::from(BASS)), OSCILLATOR, 1)[0];
    let rows = image.track(0).rows;
    let loud = heard_volume(&rows[0], &tick);
    let quiet = heard_volume(&rows[1], &tick);
    assert!(
        (quiet / loud - 3.0 / 7.0).abs() < f32::EPSILON,
        "{quiet} / {loud}"
    );
}

fn shapes_heard(image: &MusicImage, instrument: u8, ticks: usize) -> Vec<Option<u8>> {
    let built_in: Vec<usize> = (0..EXACT_SHAPES)
        .map(|shape| played_tables(&image.instrument(usize::from(shape)), OSCILLATOR, 1)[0])
        .collect();
    played_tables(
        &image.instrument(usize::from(instrument)),
        OSCILLATOR,
        ticks,
    )
    .iter()
    .map(|table| {
        built_in
            .iter()
            .position(|built_in| built_in == table)
            .map(|shape| shape as u8)
    })
    .collect()
}

#[test]
fn an_sfx_instrument_mixing_the_six_exact_shapes_plays_each_notes_own_shape_at_each_tick() {
    let sfx = sfx_instrument(
        &[
            note(24, 5, 7),
            note(36, 0, 6),
            note(31, 4, 7),
            note(24, 1, 3),
            note(27, 3, 7),
            note(12, 2, 5),
        ],
        2,
        0,
        0,
    );

    let image = exported_image(playing_bass(sfx));

    assert_eq!(
        shapes_heard(&image, BASS, 12),
        [5, 5, 0, 0, 4, 4, 1, 1, 3, 3, 2, 2].map(Some)
    );
    assert_heard(
        &heard(&image, BASS, 12),
        &repeated(
            &[
                (0.0, 1.0),
                (12.0, 6.0 / 7.0),
                (7.0, 1.0),
                (0.0, 3.0 / 7.0),
                (3.0, 1.0),
                (-12.0, 5.0 / 7.0),
            ],
            2,
        ),
    );
}

#[test]
fn a_single_shape_sfx_instrument_plays_its_shape_on_every_tick() {
    let sfx = sfx_instrument(&[note(24, SQUARE, 7), note(31, SQUARE, 5)], 2, 0, 0);

    let image = exported_image(playing_bass(sfx));

    assert_eq!(shapes_heard(&image, BASS, 4), [Some(SQUARE); 4]);
}

fn fading(pitch: u8, volume: u8, effect: u8) -> Step {
    Step::new(pitch, SQUARE, volume, effect).unwrap()
}

fn faded(semitones: f32, volume: f32, effect: u8, speed: usize) -> Vec<(f32, f32)> {
    (0..speed)
        .map(|tick| {
            let progress = tick as f32 / speed as f32;
            let ramp = match effect {
                FADE_IN => progress,
                FADE_OUT => 1.0 - progress,
                _ => 1.0,
            };
            let heard = volume * ramp;
            if heard == 0.0 {
                (0.0, 0.0)
            } else {
                (semitones, heard)
            }
        })
        .collect()
}

#[test]
fn a_looping_fade_in_and_fade_out_ramp_inside_their_notes_as_the_synth_plays_them() {
    let sfx = sfx_instrument(&[fading(24, 7, FADE_IN), fading(31, 5, FADE_OUT)], 4, 0, 2);

    let image = exported_image(playing_bass(sfx));

    let once = [
        faded(0.0, 1.0, FADE_IN, 4),
        faded(7.0, 5.0 / 7.0, FADE_OUT, 4),
    ]
    .concat();
    assert_heard(&heard(&image, BASS, 16), &[once.clone(), once].concat());
}

#[test]
fn notes_without_fades_keep_their_flat_volume_beside_faded_notes() {
    let sfx = sfx_instrument(
        &[
            note(24, SQUARE, 7),
            note(24, SQUARE, 0),
            fading(28, 6, FADE_IN),
            fading(36, 6, FADE_OUT),
        ],
        3,
        0,
        0,
    );

    let image = exported_image(playing_bass(sfx));

    assert_heard(
        &heard(&image, BASS, 15),
        &[
            faded(0.0, 1.0, 0, 3),
            faded(0.0, 0.0, 0, 3),
            faded(4.0, 6.0 / 7.0, FADE_IN, 3),
            faded(12.0, 6.0 / 7.0, FADE_OUT, 3),
            faded(0.0, 0.0, 0, 3),
        ]
        .concat(),
    );
}

#[test]
fn a_rebuilt_instrument_runs_on_through_a_repeated_pitch_and_restarts_after_a_silent_step() {
    let mut project = playing_bass(sfx_instrument(&[note(24, SQUARE, 7)], 1, 0, 0));
    let phrase = project.phrase_mut(PhraseId::new(0));
    phrase.set_length(4);
    *phrase.step_mut(0) = note(24, BASS, 7);
    *phrase.step_mut(1) = note(24, BASS, 7);
    *phrase.step_mut(2) = Step::default();
    *phrase.step_mut(3) = note(24, BASS, 7);

    let image = exported_image(project);

    let sounding = PicotronRow {
        pitch: 48,
        instrument: BASS,
        volume: 56,
        effect: 0,
        parameter: 0,
    };
    let silent = PicotronRow {
        volume: 0,
        ..PicotronRow::BLANK
    };
    assert_eq!(
        image.track(0).rows[..4],
        [sounding, sounding, silent, sounding]
    );
}

const DROP: u8 = 3;

fn dropping(pitch: u8, instrument: u8) -> Step {
    Step::new(pitch, instrument, FULL_STEP_VOLUME, DROP).unwrap()
}

fn playing_steps(steps: &[Step]) -> Project {
    let mut project = playing_bass(sfx_instrument(&[note(24, SQUARE, 7)], 1, 0, 0));
    let phrase = project.phrase_mut(PhraseId::new(0));
    phrase.set_length(steps.len() as i32);
    for (index, step) in steps.iter().enumerate() {
        *phrase.step_mut(index) = *step;
    }
    project
}

#[test]
fn a_drop_at_the_same_pitch_restarts_a_rebuilt_instrument_on_a_copy_of_it() {
    let image = exported_image(playing_steps(&[
        note(24, BASS, 7),
        dropping(24, BASS),
        note(24, BASS, 7),
    ]));

    let rows = image.track(0).rows;
    let copy = rows[1].instrument;
    assert_ne!(copy, BASS);
    assert_ne!(copy, PicotronRow::EMPTY);
    assert_eq!(
        image.instrument(usize::from(copy)),
        image.instrument(usize::from(BASS))
    );
    assert_eq!(rows[2].instrument, copy);
}

#[test]
fn a_drop_at_a_new_pitch_carries_a_rebuilt_instrument_on_by_leaving_its_instrument_unset() {
    let image = exported_image(playing_steps(&[
        note(24, BASS, 7),
        dropping(26, BASS),
        note(26, BASS, 7),
    ]));

    let rows = image.track(0).rows;
    assert_eq!(rows[1].pitch, 50);
    assert_eq!(rows[1].instrument, PicotronRow::EMPTY);
    assert_eq!(rows[2].instrument, BASS);
}

#[test]
fn a_drop_after_a_silent_step_restarts_a_rebuilt_instrument_as_any_note_there_does() {
    let image = exported_image(playing_steps(&[
        note(24, BASS, 7),
        Step::default(),
        dropping(24, BASS),
        dropping(26, BASS),
    ]));

    let rows = image.track(0).rows;
    assert_eq!(rows[2].instrument, BASS);
    assert_eq!(rows[3].instrument, PicotronRow::EMPTY);
}

#[test]
fn drops_on_a_built_in_instrument_are_written_as_they_were() {
    let image = exported_image(playing_steps(&[
        note(24, SQUARE, 7),
        dropping(24, SQUARE),
        dropping(26, SQUARE),
    ]));

    let rows = image.track(0).rows;
    let dropped = |pitch| PicotronRow {
        pitch,
        instrument: SQUARE,
        volume: 56,
        effect: b'-',
        parameter: 0x80,
    };
    assert_eq!(rows[1..3], [dropped(48), dropped(50)]);
}

#[test]
fn a_rebuilt_instrument_gets_no_copy_when_no_drop_needs_one() {
    let with_copy = exported_image(playing_steps(&[note(24, BASS, 7), dropping(24, BASS)]));
    let copy = with_copy.track(0).rows[1].instrument;

    let image = exported_image(playing_steps(&[note(24, BASS, 7), dropping(26, BASS)]));

    assert_eq!(image.instrument(usize::from(copy)).name(), "");
}

fn looping_steps(steps: &[Step], loop_start: i32) -> Project {
    let mut project = playing_steps(steps);
    project
        .phrase_mut(PhraseId::new(0))
        .set_loop(loop_start, steps.len() as i32);
    *project.phrase_mut(PhraseId::new(1)).step_mut(0) = note(24, SQUARE, 7);
    *project.chain_mut(ChainId::new(1)).entry_mut(0) = Some(ChainEntry::new(PhraseId::new(1)));
    project.set_song_cell(0, 1, Some(ChainId::new(1)));
    project
}

fn written_instruments(image: &MusicImage, rows: usize) -> Vec<u8> {
    image.track(0).rows[..rows]
        .iter()
        .map(|row| row.instrument)
        .collect()
}

#[test]
fn a_loop_ending_on_its_first_rows_pitch_moves_to_the_copy_at_its_last_new_pitch_so_it_restarts_as_it_comes_round()
 {
    let image = exported_image(looping_steps(
        &[
            note(24, BASS, 7),
            note(26, BASS, 7),
            note(24, BASS, 7),
            note(24, BASS, 7),
        ],
        0,
    ));

    let written = written_instruments(&image, 4);
    let copy = written[2];
    assert_ne!(copy, BASS);
    assert_ne!(copy, PicotronRow::EMPTY);
    assert_eq!(written, [BASS, BASS, copy, copy]);
    assert_eq!(
        image.instrument(usize::from(copy)),
        image.instrument(usize::from(BASS))
    );
}

#[test]
fn a_loop_entered_on_a_held_note_keeps_its_first_row_holding_it_on_the_first_pass() {
    let image = exported_image(looping_steps(
        &[
            note(24, BASS, 7),
            note(24, BASS, 7),
            note(26, BASS, 7),
            note(24, BASS, 7),
            note(24, BASS, 7),
        ],
        1,
    ));

    let written = written_instruments(&image, 5);
    let copy = written[3];
    assert_eq!(written, [BASS, BASS, BASS, copy, copy]);
    assert_ne!(copy, BASS);
}

#[test]
fn a_loop_that_already_restarts_as_it_comes_round_is_written_as_before() {
    let image = exported_image(looping_steps(
        &[note(24, BASS, 7), note(26, BASS, 7), note(26, BASS, 7)],
        0,
    ));

    assert_eq!(written_instruments(&image, 3), [BASS, BASS, BASS]);
}

#[test]
fn a_loop_held_on_one_note_with_no_row_free_to_move_is_written_as_before() {
    let image = exported_image(looping_steps(&[note(24, BASS, 7); 4], 0));

    assert_eq!(written_instruments(&image, 4), [BASS; 4]);
}

const TRIANGLE: u8 = 0;
const NOISE: u8 = 6;
const PHASER: u8 = 7;

type HeardTick = Vec<(Option<u8>, bool, f32, f32)>;

fn oscillators_heard(image: &MusicImage, instrument: u8, ticks: usize) -> Vec<HeardTick> {
    let tables: Vec<usize> = (TRIANGLE..=NOISE)
        .map(|slot| played_tables(&image.instrument(usize::from(slot)), OSCILLATOR, 1)[0])
        .collect();
    let full = played_ticks(&image.instrument(usize::from(SQUARE)), OSCILLATOR, 1)[0].volume;
    heard_oscillators(&image.instrument(usize::from(instrument)), ticks)
        .into_iter()
        .map(|tick| {
            tick.into_iter()
                .map(|heard| {
                    (
                        tables
                            .iter()
                            .position(|&table| table == heard.table)
                            .map(|slot| slot as u8),
                        heard.bend != 0.0,
                        heard.semitones,
                        heard.volume / full,
                    )
                })
                .collect()
        })
        .collect()
}

#[test]
fn noise_and_phaser_notes_sound_only_on_their_own_oscillators_and_other_notes_only_on_the_shape_one()
 {
    let sfx = sfx_instrument(
        &[
            note(24, SQUARE, 7),
            note(36, NOISE, 5),
            note(31, PHASER, 6),
            note(24, TRIANGLE, 7),
        ],
        1,
        0,
        0,
    );

    let image = exported_image(playing_bass(sfx));

    let heard = oscillators_heard(&image, BASS, 5);
    let sounding: Vec<Vec<(Option<u8>, bool, f32)>> = heard
        .iter()
        .map(|tick| {
            tick.iter()
                .map(|&(table, detuned, semitones, _)| (table, detuned, semitones))
                .collect()
        })
        .collect();
    assert_eq!(
        sounding,
        [
            vec![(Some(SQUARE), false, 0.0)],
            vec![(Some(NOISE), false, 12.0 - 72.0)],
            vec![(Some(TRIANGLE), false, 7.0), (Some(TRIANGLE), true, 7.0)],
            vec![(Some(TRIANGLE), false, 0.0)],
            vec![],
        ]
    );
    let phaser_volumes: Vec<f32> = heard[2].iter().map(|heard| heard.3).collect();
    for (actual, expected) in phaser_volumes.iter().zip([6.0 / 7.0, 3.0 / 7.0]) {
        assert!((actual - expected).abs() <= ONE_LEVEL, "{phaser_volumes:?}");
    }
}

fn noise_inside_and_built_in(pitch: u8, volume: u8) -> (f32, f32) {
    let mut project = playing_bass(sfx_instrument(&[note(pitch, NOISE, volume)], 1, 0, 0));
    let phrase = project.phrase_mut(PhraseId::new(0));
    phrase.set_length(2);
    *phrase.step_mut(0) = note(24, BASS, FULL_STEP_VOLUME);
    *phrase.step_mut(1) = note(pitch, NOISE, volume);

    let image = exported_image(project);

    let rows = image.track(0).rows;
    let inside = heard_oscillators(&image.instrument(usize::from(BASS)), 1)[0][0];
    let built_in = played_ticks(&image.instrument(usize::from(NOISE)), OSCILLATOR, 1)[0];
    (
        f32::from(rows[0].volume) * inside.volume,
        heard_volume(&rows[1], &built_in),
    )
}

#[test]
fn noise_inside_an_sfx_instrument_played_at_c2_is_as_loud_as_the_built_in_noise_at_its_pitch() {
    for (pitch, volume) in [(24, 7), (12, 3), (36, 5), (60, 7)] {
        let (inside, built_in) = noise_inside_and_built_in(pitch, volume);
        assert!(
            (inside / built_in - 1.0).abs() < 0.02,
            "pitch {pitch} volume {volume}: {inside} against {built_in}"
        );
    }
}

const SLIDE: u8 = 1;
const VIBRATO: u8 = 2;
const ARP_FAST: u8 = 6;

fn eighteen_notes_with_dropped_effects() -> Vec<Step> {
    (0..18u8)
        .map(|index| {
            let effect = match index {
                1 => SLIDE,
                2 => VIBRATO,
                3 => ARP_FAST,
                _ => 0,
            };
            Step::new(24 + index, SQUARE, 1 + index % 7, effect).unwrap()
        })
        .collect()
}

fn plain(steps: &[Step], indexes: impl Iterator<Item = usize>) -> Vec<(f32, f32)> {
    indexes
        .map(|index| {
            let step = steps[index];
            (
                f32::from(step.pitch()) - 24.0,
                f32::from(step.volume()) / 7.0,
            )
        })
        .collect()
}

#[test]
fn a_partly_carried_sfx_instrument_still_plays_its_first_16_notes_plain_then_falls_silent() {
    let steps = eighteen_notes_with_dropped_effects();
    let mut sfx = sfx_instrument(&steps, 1, 0, 0);
    sfx.filters.set_noiz(true);
    sfx.filters.set_reverb(1);

    let image = exported_image(playing_bass(sfx));

    let mut expected = plain(&steps, 0..16);
    expected.extend([(0.0, 0.0); 2]);
    assert_heard(&heard(&image, BASS, 18), &expected);
}

#[test]
fn a_loop_ending_past_16_notes_loops_back_after_the_16th() {
    let steps = eighteen_notes_with_dropped_effects();

    let image = exported_image(playing_bass(sfx_instrument(&steps, 1, 2, 18)));

    let expected = plain(&steps, (0..16).chain(2..16).chain(2..4));
    assert_heard(&heard(&image, BASS, 32), &expected);
}

#[test]
fn a_loop_starting_past_16_notes_is_dropped_with_them() {
    let steps = eighteen_notes_with_dropped_effects();

    let image = exported_image(playing_bass(sfx_instrument(&steps, 1, 16, 18)));

    let mut expected = plain(&steps, 0..16);
    expected.extend([(0.0, 0.0); 4]);
    assert_heard(&heard(&image, BASS, 20), &expected);
}

#[test]
fn a_fade_in_after_an_audible_note_plays_plain_and_the_other_fades_still_ramp() {
    let sfx = sfx_instrument(
        &[
            fading(24, 7, 0),
            fading(28, 6, FADE_IN),
            fading(31, 5, FADE_OUT),
        ],
        4,
        0,
        0,
    );

    let image = exported_image(playing_bass(sfx));

    let expected = [
        faded(0.0, 1.0, 0, 4),
        faded(4.0, 6.0 / 7.0, 0, 4),
        faded(7.0, 5.0 / 7.0, FADE_OUT, 4),
        vec![(0.0, 0.0); 4],
    ]
    .concat();
    assert_heard(&heard(&image, BASS, 16), &expected);
}

#[test]
fn a_fade_out_before_an_audible_note_plays_plain_and_the_other_fades_still_ramp() {
    let sfx = sfx_instrument(
        &[
            fading(24, 7, FADE_OUT),
            fading(28, 6, 0),
            fading(28, 0, 0),
            fading(31, 5, FADE_IN),
        ],
        4,
        0,
        0,
    );

    let image = exported_image(playing_bass(sfx));

    let expected = [
        faded(0.0, 1.0, 0, 4),
        faded(4.0, 6.0 / 7.0, 0, 4),
        vec![(0.0, 0.0); 4],
        faded(7.0, 5.0 / 7.0, FADE_IN, 4),
        vec![(0.0, 0.0); 4],
    ]
    .concat();
    assert_heard(&heard(&image, BASS, 20), &expected);
}

fn fade_in_then_plain_until(notes: u8, last_effect: u8) -> Vec<Step> {
    (0..notes)
        .map(|index| {
            let effect = match index {
                0 => FADE_IN,
                15 => last_effect,
                _ => 0,
            };
            fading(24 + index, 7, effect)
        })
        .collect()
}

#[test]
fn an_instrument_with_fades_glides_its_16th_note_to_silence_when_it_doesnt_loop() {
    for notes in [16, 18] {
        for last_effect in [0, FADE_OUT] {
            let steps = fade_in_then_plain_until(notes, last_effect);

            let image = exported_image(playing_bass(sfx_instrument(&steps, 4, 0, 0)));

            let expected = [
                faded(0.0, 1.0, FADE_IN, 4),
                (1..15u8)
                    .flat_map(|index| faded(f32::from(index), 1.0, 0, 4))
                    .collect(),
                faded(15.0, 1.0, FADE_OUT, 4),
                vec![(0.0, 0.0); 4],
            ]
            .concat();
            assert_heard(&heard(&image, BASS, 68), &expected);
        }
    }
}

fn two_notes_heard_at(speed: u8, step_ticks: usize) {
    let sfx = sfx_instrument(&[note(24, SQUARE, 7), note(31, SQUARE, 4)], speed, 0, 0);

    let image = exported_image(playing_bass(sfx));

    assert_heard(
        &heard(&image, BASS, 3 * step_ticks),
        &repeated(&[(0.0, 1.0), (7.0, 4.0 / 7.0), (0.0, 0.0)], step_ticks),
    );
}

#[test]
fn an_sfx_instrument_at_an_even_speed_up_to_48_steps_exactly_at_its_speed() {
    for speed in [18, 20, 32, 48] {
        two_notes_heard_at(speed, usize::from(speed));
    }
}

#[test]
fn an_sfx_instrument_at_a_multiple_of_4_up_to_176_steps_exactly_at_its_speed() {
    for speed in [52, 112, 176] {
        two_notes_heard_at(speed, usize::from(speed));
    }
}

#[test]
fn any_other_speed_steps_at_the_nearest_step_length_picotron_plays() {
    for (speed, step_ticks) in [
        (17, 16),
        (19, 18),
        (51, 52),
        (53, 52),
        (200, 176),
        (255, 176),
    ] {
        two_notes_heard_at(speed, step_ticks);
    }
}

const PICOTUNES_VOL_2_TUNE_PATTERN: usize = 56;
const RESTART_COPIES: u8 = 16;

fn picotunes_vol_2() -> Project {
    let png = include_bytes!("fixtures/picotron/picotunes_vol_2.p8.png");
    import(&Cart::read(png).unwrap(), "picotunes_vol_2.p8.png").project
}

fn custom_instruments_played(image: &MusicImage) -> Vec<u8> {
    let mut played: Vec<u8> = playing_patterns(image)
        .flat_map(|pattern| playing_tracks(image, pattern))
        .flatten()
        .flat_map(|track| played_rows(&track).to_vec())
        .filter(|row| plays(row) && (8..0xFF).contains(&row.instrument))
        .map(|row| {
            if row.instrument >= RESTART_COPIES {
                row.instrument - 8
            } else {
                row.instrument
            }
        })
        .collect();
    played.sort_unstable();
    played.dedup();
    played
}

fn lost_by(losses: &[PicotronLoss], instruments: &[u8]) -> Vec<(u8, Vec<String>)> {
    losses
        .iter()
        .filter_map(|loss| match loss {
            PicotronLoss::CustomInstrument {
                instrument,
                lost: InstrumentLoss::Parts(parts),
                ..
            } if instruments.contains(instrument) => {
                Some((*instrument, parts.iter().map(ToString::to_string).collect()))
            }
            PicotronLoss::CustomInstrument {
                instrument,
                lost: InstrumentLoss::Placeholder,
                ..
            } if instruments.contains(instrument) => {
                Some((*instrument, vec!["PLACEHOLDER".to_owned()]))
            }
            _ => None,
        })
        .collect()
}

fn looping(
    notes: &[(f32, f32)],
    loop_start: usize,
    ticks_per_note: usize,
    ticks: usize,
) -> Vec<(f32, f32)> {
    let mut each = notes.to_vec();
    while each.len() * ticks_per_note < ticks {
        each.extend_from_within(loop_start..notes.len());
    }
    let mut heard = repeated(&each, ticks_per_note);
    heard.truncate(ticks);
    heard
}

#[test]
fn the_picotunes_vol_2_tune_at_pattern_56_rebuilds_sfx_instruments_1_6_and_7() {
    let project = picotunes_vol_2();
    let tune = project
        .tunes()
        .into_iter()
        .find(|tune| tune.contains(PICOTUNES_VOL_2_TUNE_PATTERN))
        .unwrap();
    assert_eq!(tune.first_row(), PICOTUNES_VOL_2_TUNE_PATTERN);

    let exported = export(&project, &new_picotron_cart()).unwrap();
    let image = music_image(&exported.cart_bytes, &music_file_path(tune.number(), None));

    assert_eq!(custom_instruments_played(&image), [9, 0xE, 0xF]);
    assert_eq!(
        lost_by(&exported.losses, &[9, 0xE, 0xF]),
        [(9, vec!["FADE IN".to_owned(), "FADE OUT".to_owned()])]
    );

    let ticks = 160;
    assert_heard(
        &heard(&image, 9, ticks),
        &looping(
            &[
                (-5.0, 1.0),
                (-4.0, 1.0),
                (0.0, 1.0),
                (0.0, 6.0 / 7.0),
                (0.0, 5.0 / 7.0),
                (0.0, 4.0 / 7.0),
                (0.0, 3.0 / 7.0),
                (0.0, 2.0 / 7.0),
                (0.0, 1.0 / 7.0),
                (0.0, 1.0 / 7.0),
            ],
            8,
            8,
            ticks,
        ),
    );
    assert_heard(
        &heard(&image, 0xE, ticks),
        &looping(
            &[(0.0, 1.0), (2.0, 1.0), (-3.0, 1.0), (-2.0, 1.0)],
            0,
            9,
            ticks,
        ),
    );
    assert_heard(
        &heard(&image, 0xF, ticks),
        &looping(
            &[(0.0, 1.0), (-2.0, 1.0), (-5.0, 1.0), (-7.0, 1.0)],
            0,
            9,
            ticks,
        ),
    );
}
