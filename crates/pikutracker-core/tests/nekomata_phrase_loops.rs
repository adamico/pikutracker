mod nekomata_support;
mod picotron_support;
mod support;

use nekomata_support::projects::{
    ARP_FAST, DROP, FADE_IN, LAST_HOP_TARGET, NONE, SAW, SLIDE, VIBRATO, argument, beside_a_row_of,
    exported_without_a_loss, looping, note_name, one_phrase, song_in,
};
use nekomata_support::song::{REST, TIE, TimedStep};
use pikutracker_core::project::{PhraseId, Project, Step};

const LARGEST_VOLUME_ERROR: f64 = 1e-9;

fn saw(pitch: u8, volume: u8, effect: u8) -> Step {
    Step::new(pitch, SAW, volume, effect).unwrap()
}

fn repeated(speed: i32, steps: &[Step], loop_start: i32, steps_in_the_row: i32) -> Project {
    beside_a_row_of(
        looping(one_phrase(speed, steps), loop_start, steps.len() as i32),
        speed,
        steps_in_the_row,
    )
}

fn timed(project: &Project) -> Vec<TimedStep> {
    song_in(&exported_without_a_loss(project)).timed_steps(0, 0)
}

fn notes(steps: &[TimedStep]) -> Vec<&str> {
    steps.iter().map(|step| step.note.as_str()).collect()
}

fn written_steps(project: &Project) -> usize {
    song_in(&exported_without_a_loss(project))
        .phrase_at(0, 0)
        .unwrap()
        .steps
        .len()
}

#[test]
fn a_note_held_into_a_loop_that_ends_on_a_rest_is_struck_on_each_repeat() {
    let held = saw(24, 5, NONE);

    let steps = timed(&repeated(12, &[held, held, held, Step::default()], 1, 10));

    assert_eq!(
        notes(&steps),
        ["C4", TIE, TIE, REST, "C4", TIE, REST, "C4", TIE, REST]
    );
}

#[test]
fn a_note_held_into_a_loop_that_ends_on_another_pitch_is_struck_on_each_repeat() {
    let held = saw(24, 5, NONE);

    let steps = timed(&repeated(12, &[held, held, saw(36, 5, NONE)], 1, 7));

    assert_eq!(notes(&steps), ["C4", TIE, "C5", "C4", "C5", "C4", "C5"]);
}

#[test]
fn a_note_held_into_a_loop_has_its_own_volume_on_each_repeat() {
    let project = repeated(
        12,
        &[saw(24, 7, NONE), saw(24, 7, NONE), saw(24, 3, NONE)],
        1,
        6,
    );

    let steps = timed(&project);

    assert_eq!(notes(&steps), ["C4", TIE, TIE, TIE, TIE, TIE]);
    for (step, sevenths) in steps.iter().zip([7.0, 7.0, 3.0, 7.0, 3.0, 7.0]) {
        assert!(
            (step.volume - sevenths / 7.0).abs() < LARGEST_VOLUME_ERROR,
            "{step:?}"
        );
    }
    assert_eq!(written_steps(&project), 3);
}

#[test]
fn a_note_held_into_a_loop_that_ends_on_vibrato_or_a_drop_plays_straight_on_each_repeat() {
    for effect in [VIBRATO, DROP] {
        let held = saw(24, 5, NONE);
        let speed = 1;

        let steps = timed(&repeated(speed, &[held, held, saw(24, 5, effect)], 1, 7));

        for repeat in [3, 5] {
            assert_eq!(steps[repeat].note, "C4", "{effect}");
            assert_eq!(argument(&steps[repeat], "PVB"), None, "{effect}");
            assert_eq!(argument(&steps[repeat], "PBN"), None, "{effect}");
        }
    }
}

#[test]
fn a_loop_that_ends_as_it_was_entered_writes_no_more_steps_than_the_phrase_has() {
    let held = saw(24, 5, NONE);
    for (steps, loop_start) in [
        (vec![held; 4], 1),
        (vec![held; 4], 0),
        (vec![saw(36, 5, NONE), held, saw(31, 5, NONE)], 1),
        (vec![saw(24, 5, VIBRATO); 4], 2),
    ] {
        let project = repeated(8, &steps, loop_start, 17);

        assert_eq!(written_steps(&project), steps.len(), "{loop_start}");
    }
}

#[test]
fn an_arpeggio_held_into_a_loop_that_ends_on_a_rest_is_struck_on_each_repeat() {
    let mut steps: Vec<Step> = [24, 28, 31, 36]
        .map(|pitch| saw(pitch, 5, ARP_FAST))
        .to_vec();
    steps[3] = Step::new(36, SAW, 0, NONE).unwrap();

    let timed = timed(&repeated(16, &steps, 2, 8));

    let steps_written = timed.len() / 8;
    for repeat in [4, 6] {
        let first = &timed[repeat * steps_written];
        assert_eq!(first.note, note_name(24), "{first:?}");
        assert_eq!(argument(first, "PSL"), None, "{first:?}");
    }
}

#[test]
fn a_full_length_loop_with_a_fade_and_other_repeats_stays_in_reach_of_hop() {
    let mut steps = vec![saw(24, 5, NONE); 32];
    steps[10] = saw(24, 5, FADE_IN);
    steps[20] = saw(31, 5, SLIDE);
    steps[31] = Step::default();
    let project = repeated(16, &steps, 1, 32);
    let mut longer = project.clone();
    longer.phrase_mut(PhraseId::new(1)).set_speed(32);

    let song = song_in(&exported_without_a_loss(&longer));

    let hops: Vec<u8> = song
        .phrase_at(0, 0)
        .unwrap()
        .steps
        .iter()
        .flat_map(|step| &step.commands)
        .filter_map(|command| command.strip_prefix("HOP"))
        .map(|to| u8::from_str_radix(to, 16).unwrap())
        .collect();
    assert_eq!(hops.len(), 2, "{hops:?}");
    assert!(hops.iter().all(|&to| to <= LAST_HOP_TARGET), "{hops:?}");
}
