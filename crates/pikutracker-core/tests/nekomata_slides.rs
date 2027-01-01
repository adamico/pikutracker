mod nekomata_support;
mod picotron_support;
mod support;

use nekomata_support::projects::{
    NEKOMATA_TICKS_PER_STEP, NONE, SAW, SLIDE, argument, beside_a_row_of, exported_without_a_loss,
    looping, one_phrase, song_in,
};
use nekomata_support::song::{TIE, TimedStep};
use pikutracker_core::project::{CustomInstrument, InstrumentSound, Project, SfxInstrument, Step};

const BASS: u8 = 9;
const LARGEST_VOLUME_ERROR: f64 = 1e-9;

fn step(pitch: u8, instrument: u8, volume: u8, effect: u8) -> Step {
    Step::new(pitch, instrument, volume, effect).unwrap()
}

fn saw(pitch: u8, volume: u8, effect: u8) -> Step {
    step(pitch, SAW, volume, effect)
}

fn timed(project: &Project) -> Vec<TimedStep> {
    song_in(&exported_without_a_loss(project)).timed_steps(0, 0)
}

fn assert_moves(steps: &[TimedStep], from_tick: usize, speed: usize, volumes: (f64, f64)) {
    let (from, to) = volumes;
    let in_the_step: Vec<&TimedStep> = steps
        .iter()
        .filter(|step| {
            (from_tick as f64 - 1e-6..(from_tick + speed) as f64 - 1e-6).contains(&step.tick)
        })
        .collect();
    assert!(in_the_step.len() > 1, "{in_the_step:?}");
    for step in in_the_step {
        let heard: Vec<usize> = (from_tick..from_tick + speed)
            .filter(|&tick| {
                (step.tick - 1e-6..step.tick + step.ticks - 1e-6).contains(&(tick as f64))
            })
            .collect();
        let sevenths: f64 = heard
            .iter()
            .map(|tick| from + (to - from) * (tick - from_tick) as f64 / speed as f64)
            .sum::<f64>()
            / heard.len() as f64;
        assert!(
            (step.volume - sevenths / 7.0).abs() < LARGEST_VOLUME_ERROR,
            "{sevenths} sevenths, not {step:?}"
        );
    }
}

#[test]
fn a_slide_to_another_volume_moves_there_across_its_step_as_the_tracker_does() {
    for (from, to) in [(7, 1), (2, 6), (5, 0)] {
        let steps = timed(&one_phrase(16, &[saw(24, from, NONE), saw(36, to, SLIDE)]));

        assert_moves(&steps, 16, 16, (from.into(), to.into()));
        let slide = steps.iter().find(|step| step.note == "C5").unwrap();
        let glide = f64::from(argument(slide, "PSL").unwrap()) * slide.ticks;
        assert!((glide / NEKOMATA_TICKS_PER_STEP - 16.0).abs() < 1e-6);
        assert!(
            steps
                .iter()
                .filter(|step| step.tick > slide.tick)
                .all(|step| step.note == TIE)
        );
    }
}

#[test]
fn a_slide_at_speed_1_plays_at_the_volume_it_comes_from() {
    let steps = timed(&one_phrase(1, &[saw(24, 7, NONE), saw(36, 1, SLIDE)]));

    assert!((steps[1].volume - 1.0).abs() < LARGEST_VOLUME_ERROR);
}

#[test]
fn a_slide_that_keeps_its_volume_keeps_one_nekomata_step_per_step() {
    let after_silence = [saw(24, 5, NONE), Step::default(), saw(36, 2, SLIDE)];
    let steady = [saw(24, 5, NONE), saw(36, 5, SLIDE)];
    for steps in [&after_silence[..], &steady] {
        assert_eq!(timed(&one_phrase(16, steps)).len(), steps.len());
    }
}

#[test]
fn a_slide_on_a_held_sfx_instrument_moves_its_volume_without_starting_it_again() {
    let mut project = one_phrase(16, &[step(24, BASS, 7, NONE), step(24, BASS, 1, SLIDE)]);
    project.set_custom_instrument(
        BASS,
        Some(CustomInstrument {
            name: None,
            sound: InstrumentSound::Sfx(SfxInstrument {
                steps: vec![saw(24, 7, NONE)],
                loop_end: 1,
                ..SfxInstrument::default()
            }),
        }),
    );

    let steps = timed(&project);

    assert_moves(&steps, 16, 16, (7.0, 1.0));
    assert!(steps[1..].iter().all(|step| step.note == TIE), "{steps:?}");
}

#[test]
fn a_slide_that_starts_a_phrase_loop_moves_from_the_volume_the_loop_ends_at() {
    let steps = [saw(24, 7, NONE), saw(31, 1, SLIDE), saw(36, 5, NONE)];
    let project = beside_a_row_of(looping(one_phrase(8, &steps), 1, 3), 8, 5);

    let steps = timed(&project);

    assert_moves(&steps, 8, 8, (7.0, 1.0));
    assert_moves(&steps, 24, 8, (5.0, 1.0));
}
