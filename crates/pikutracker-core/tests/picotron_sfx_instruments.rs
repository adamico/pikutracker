mod picotron_support;

use picotron_support::envelope_playback::{heard_volume, played_tables, played_ticks};
use picotron_support::{MUSIC_FILE, exported, music_image, note, project_playing};
use pikutracker_core::picotron_cart::{
    MusicImage, PicotronEnvelope, PicotronInstrument, PicotronKnob,
};
use pikutracker_core::project::{
    CustomInstrument, Filters, InstrumentSound, PhraseId, Project, SfxInstrument, Step,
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
