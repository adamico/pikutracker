mod nekomata_support;
mod picotron_support;
mod support;

use nekomata_support::projects::{
    DROP, NEKOMATA_TICKS_PER_STEP, NONE, SAW, SLIDE, argument, beside_a_row_of,
    exported_without_a_loss, looping, one_phrase, song_in,
};
use nekomata_support::song::TIE;
use pikutracker_core::project::Step;

const BEND_UNITS_PER_SEMITONE: f64 = 16.0;
const LOWEST_BEND_IN_SEMITONES: f64 = -48.0;
const LARGEST_BEND_ERROR_IN_SEMITONES: f64 = 1.0;

fn saw(pitch: u8, effect: u8) -> Step {
    Step::new(pitch, SAW, 5, effect).unwrap()
}

fn semitones_fallen_in_the_tracker(progress: f64) -> f64 {
    (12.0 * (1.0 - progress).log2()).max(LOWEST_BEND_IN_SEMITONES)
}

#[test]
fn a_drop_falls_evenly_in_frequency_as_in_the_tracker_at_any_speed() {
    for speed in [3, 8, 11, 16, 24, 32, 100] {
        let project = one_phrase(speed, &[saw(24, NONE), saw(24, DROP), saw(36, NONE)]);

        let steps = song_in(&exported_without_a_loss(&project)).timed_steps(0, 0);

        let ticks = f64::from(speed);
        let falling: Vec<_> = steps
            .iter()
            .filter(|step| (ticks - 1e-6..2.0 * ticks - 1e-6).contains(&step.tick))
            .collect();
        assert_eq!(falling[0].note, TIE);
        assert_eq!(falling.len(), (speed as usize).min(8), "{speed}");
        let mut bend = 0.0;
        for step in falling {
            let rate = argument(step, "PBN").map_or(0, |rate| rate as i8);
            bend += f64::from(rate) / BEND_UNITS_PER_SEMITONE * NEKOMATA_TICKS_PER_STEP;
            let tick = step.tick + step.ticks - ticks;
            if tick <= 0.8 * ticks {
                let expected = semitones_fallen_in_the_tracker((tick - 0.5) / ticks);
                assert!(
                    (bend - expected).abs() <= LARGEST_BEND_ERROR_IN_SEMITONES,
                    "speed {speed}, tick {tick}: {bend} is not {expected}"
                );
            }
        }
        let after = steps
            .iter()
            .find(|step| step.tick > 2.0 * ticks - 1e-6)
            .unwrap();
        assert_eq!(after.note, "C5");
    }
}

#[test]
fn a_drop_at_speed_1_stays_on_its_pitch_as_in_the_tracker() {
    let project = one_phrase(1, &[saw(24, DROP), saw(36, NONE)]);

    let steps = song_in(&exported_without_a_loss(&project)).timed_steps(0, 0);

    assert_eq!(argument(&steps[0], "PBN"), None);
}

#[test]
fn a_drop_lets_go_of_its_note_before_a_slide_which_glides_from_the_drops_own_pitch() {
    let after = |effect| {
        let steps = [saw(36, NONE), saw(36, DROP), saw(40, effect)];
        let project = one_phrase(16, &steps);
        song_in(&exported_without_a_loss(&project)).timed_steps(0, 0)
    };

    let before_a_slide = after(SLIDE);
    let falling = before_a_slide.iter().rposition(|step| step.tick < 31.9);
    assert_eq!(argument(&before_a_slide[falling.unwrap()], "OFF"), Some(5));
    assert!(
        after(NONE)
            .iter()
            .all(|step| argument(step, "OFF").is_none())
    );
}

#[test]
fn a_drop_that_ends_a_loop_lets_go_before_the_slide_that_starts_it() {
    let steps = [saw(24, NONE), saw(36, SLIDE), saw(36, DROP)];
    let project = beside_a_row_of(looping(one_phrase(16, &steps), 1, 3), 16, 5);

    let song = song_in(&exported_without_a_loss(&project));

    let dropped = song
        .timed_steps(0, 0)
        .into_iter()
        .filter(|step| argument(step, "OFF").is_some());
    assert_eq!(dropped.count(), 2);
}
