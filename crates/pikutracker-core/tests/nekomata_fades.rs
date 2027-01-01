mod nekomata_support;
mod picotron_support;
mod support;

use nekomata_support::song::{NekomataSong, REST, TIE, TimedStep};
use nekomata_support::{exported, in_game};
use picotron_support::{note, project_playing};
use pikutracker_core::project::{ChainEntry, ChainId, PhraseId, Project, Step};

const SONG: &str = "songs/song.lua";
const SLIDE: u8 = 1;
const VIBRATO: u8 = 2;
const DROP: u8 = 3;
const FADE_IN: u8 = 4;
const FADE_OUT: u8 = 5;
const ARP_FAST: u8 = 6;
const ARP_SLOW: u8 = 7;
const LAST_HOP_TARGET: usize = 0xFE;
const NEKOMATA_TICKS_PER_STEP: f64 = 6.0;

fn with_effect(pitch: u8, effect: u8) -> Step {
    Step::new(pitch, 2, 7, effect).unwrap()
}

fn plain(pitch: u8) -> Step {
    note(pitch, 2, 7)
}

fn at_speed(speed: i32, steps: &[Step]) -> Project {
    let mut project = project_playing(&[(0, steps)], &[[Some(0), None, None, None]]);
    let phrase = project.phrase_mut(PhraseId::new(0));
    phrase.set_speed(speed);
    phrase.set_length(steps.len() as i32);
    project
}

fn song(project: &Project) -> NekomataSong {
    exported(project).song(&in_game(SONG))
}

fn timed(project: &Project) -> Vec<TimedStep> {
    song(project).timed_steps(0, 0)
}

fn onsets(steps: &[TimedStep]) -> Vec<(usize, &str)> {
    steps
        .iter()
        .filter(|step| step.note != TIE && step.note != REST)
        .map(|step| {
            let tick = step.tick.round();
            assert!((step.tick - tick).abs() < 1e-6, "{step:?}");
            (tick as usize, step.note.as_str())
        })
        .collect()
}

fn end_tick(steps: &[TimedStep]) -> f64 {
    steps.last().map_or(0.0, |step| step.tick + step.ticks)
}

fn mean_volume(steps: &[TimedStep], from: f64, to: f64) -> f64 {
    let heard: f64 = steps
        .iter()
        .map(|step| {
            let overlap = (step.tick + step.ticks).min(to) - step.tick.max(from);
            step.volume * overlap.max(0.0)
        })
        .sum();
    heard / (to - from)
}

fn assert_near(actual: f64, expected: f64, tolerance: f64, what: &str) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{what}: {actual} is not {expected}"
    );
}

#[test]
fn a_fade_in_is_a_note_then_ties_that_rise_each_tick_as_the_tracker_does() {
    let steps = timed(&at_speed(8, &[with_effect(24, FADE_IN)]));

    let volumes: Vec<f64> = steps.iter().map(|step| step.volume).collect();
    assert_eq!(volumes, [0.0, 0.125, 0.25, 0.375, 0.5, 0.625, 0.75, 0.875]);
    assert_eq!(steps[0].note, "C4");
    assert!(steps[1..].iter().all(|step| step.note == TIE), "{steps:?}");
}

#[test]
fn a_fade_out_of_a_held_note_falls_without_a_new_note_and_the_next_step_is_loud_again() {
    let steps = timed(&at_speed(
        24,
        &[plain(24), with_effect(24, FADE_OUT), plain(24)],
    ));

    assert_eq!(onsets(&steps), [(0, "C4")]);
    assert_near(mean_volume(&steps, 0.0, 24.0), 1.0, 1e-9, "held");
    assert_near(mean_volume(&steps, 24.0, 27.0), 23.0 / 24.0, 1e-9, "start");
    assert_near(mean_volume(&steps, 36.0, 39.0), 11.0 / 24.0, 1e-9, "half");
    assert_near(mean_volume(&steps, 45.0, 48.0), 2.0 / 24.0, 1e-9, "end");
    assert_near(mean_volume(&steps, 48.0, 72.0), 1.0, 1e-9, "after");
}

#[test]
fn a_fade_is_as_loud_as_the_trackers_over_its_step_at_any_speed() {
    for speed in [1, 2, 3, 5, 7, 11, 16, 24, 255] {
        let ticks = f64::from(speed);
        let steps = timed(&at_speed(
            speed,
            &[with_effect(24, FADE_IN), with_effect(36, FADE_OUT)],
        ));

        let risen = (ticks - 1.0) / (2.0 * ticks);
        let what = format!("speed {speed}");
        assert_near(mean_volume(&steps, 0.0, ticks), risen, 1e-9, &what);
        assert_near(
            mean_volume(&steps, ticks, 2.0 * ticks),
            1.0 - risen,
            1e-9,
            &what,
        );
        assert_near(end_tick(&steps), 2.0 * ticks, 1e-6, &what);
    }
}

#[test]
fn only_the_phrase_with_a_heard_fade_is_split() {
    let fade = [with_effect(24, FADE_OUT), plain(24)];
    let silent_fade = [Step::new(24, 2, 0, FADE_OUT).unwrap(), plain(24)];
    let mut project = project_playing(
        &[(0, &fade), (1, &silent_fade), (2, &[plain(24), plain(26)])],
        &[[Some(0), Some(1), Some(2), None]],
    );
    for phrase in 0..3 {
        project.phrase_mut(PhraseId::new(phrase)).set_length(2);
    }

    let song = song(&project);

    assert!(song.phrase_at(0, 0).unwrap().steps.len() > 2);
    for track in [1, 2] {
        assert_eq!(song.phrase_at(0, track).unwrap().steps.len(), 2);
    }
    let speed = f64::from(project.phrase(PhraseId::new(0)).speed());
    assert_near(song.row_ticks(0), 2.0 * speed, 1e-6, "row");
}

fn beside_a_row_of(project: &mut Project, ticks: i32) {
    let ruler = PhraseId::new(1);
    let phrase = project.phrase_mut(ruler);
    phrase.set_speed(1);
    phrase.set_length(32.min(ticks));
    if ticks > 32 {
        assert_eq!(ticks % 32, 0);
        phrase.set_speed(ticks / 32);
    }
    *project.chain_mut(ChainId::new(1)).entry_mut(0) = Some(ChainEntry::new(ruler));
    project.set_song_cell(0, 1, Some(ChainId::new(1)));
}

#[test]
fn a_phrase_loop_in_a_split_phrase_repeats_on_the_trackers_ticks() {
    let mut project = at_speed(
        10,
        &[plain(12), plain(14), with_effect(16, FADE_OUT), plain(17)],
    );
    project.phrase_mut(PhraseId::new(0)).set_loop(1, 4);
    beside_a_row_of(&mut project, 96);

    assert_eq!(
        onsets(&timed(&project)),
        [
            (0, "C3"),
            (10, "D3"),
            (20, "E3"),
            (30, "F3"),
            (40, "D3"),
            (50, "E3"),
            (60, "F3"),
            (70, "D3"),
            (80, "E3"),
            (90, "F3"),
        ]
    );
}

#[test]
fn a_loop_on_the_last_step_of_the_longest_split_phrase_is_in_reach_of_hop() {
    let mut steps = vec![plain(12); 31];
    steps.push(with_effect(24, FADE_OUT));
    let mut project = at_speed(1, &steps);
    for speed in [8, 24, 255] {
        let phrase = project.phrase_mut(PhraseId::new(0));
        phrase.set_speed(speed);
        phrase.set_loop(31, 32);
        let song = song(&project);

        let ending = song.phrase_at(0, 0).unwrap().steps.last().unwrap();
        let target = ending.commands.last().unwrap().strip_prefix("HOP").unwrap();
        let target = usize::from_str_radix(target, 16).unwrap();
        assert!(target <= LAST_HOP_TARGET, "{target}");
        assert_eq!(song.phrase_at(0, 0).unwrap().steps[target].note, "C4");
    }
}

#[test]
fn a_held_note_at_the_loop_start_is_loud_again_after_a_fade_ends_the_loop() {
    let mut project = at_speed(8, &[plain(24), plain(24), with_effect(24, FADE_OUT)]);
    project.phrase_mut(PhraseId::new(0)).set_loop(1, 3);
    beside_a_row_of(&mut project, 32);

    let steps = timed(&project);

    assert_near(mean_volume(&steps, 24.0, 32.0), 1.0, 1e-9, "repeat");
}

#[test]
fn a_cut_copy_of_a_split_phrase_plays_up_to_the_end_of_its_chain_row() {
    for row_ticks in [1, 5, 25, 29, 30, 31] {
        let mut project = at_speed(
            10,
            &[
                plain(12),
                with_effect(14, FADE_OUT),
                plain(16),
                plain(17),
                plain(19),
            ],
        );
        project.phrase_mut(PhraseId::new(0)).set_loop(0, 5);
        beside_a_row_of(&mut project, row_ticks);

        let song = song(&project);
        let steps = song.timed_steps(0, 0);

        let what = format!("row of {row_ticks} ticks");
        assert_near(song.row_ticks(0), f64::from(row_ticks), 1e-6, &what);
        assert_near(end_tick(&steps), f64::from(row_ticks), 1e-6, &what);
        let expected: Vec<(usize, &str)> = [(0, "C3"), (10, "D3"), (20, "E3"), (30, "F3")]
            .into_iter()
            .filter(|&(tick, _)| tick < row_ticks as usize)
            .collect();
        assert_eq!(onsets(&steps), expected, "{what}");
    }
}

#[test]
fn a_cut_one_part_before_the_end_of_the_longest_split_phrase_stays_in_reach_of_hop() {
    let mut steps = vec![plain(12); 31];
    steps.push(with_effect(24, FADE_OUT));
    let mut project = at_speed(8, &steps);
    project.phrase_mut(PhraseId::new(0)).set_loop(0, 32);
    let ruler = PhraseId::new(1);
    project.phrase_mut(ruler).set_speed(17);
    project.phrase_mut(ruler).set_length(15);
    *project.chain_mut(ChainId::new(1)).entry_mut(0) = Some(ChainEntry::new(ruler));
    project.set_song_cell(0, 1, Some(ChainId::new(1)));

    let song = song(&project);

    assert_near(song.row_ticks(0), 255.0, 1e-6, "row");
    assert_near(end_tick(&song.timed_steps(0, 0)), 255.0, 1e-6, "end");
}

fn effect_step(speed: i32, effect: u8) -> TimedStep {
    let steps = timed(&at_speed(
        speed,
        &[
            with_effect(24, FADE_OUT),
            plain(12),
            with_effect(19, effect),
            plain(24),
        ],
    ));
    steps
        .into_iter()
        .find(|step| step.tick > 1.9 * f64::from(speed))
        .unwrap()
}

fn argument(step: &TimedStep, command: &str) -> u8 {
    let digits = step
        .commands
        .iter()
        .find_map(|written| written.strip_prefix(command))
        .unwrap_or_else(|| panic!("no {command} in {step:?}"));
    u8::from_str_radix(digits, 16).unwrap()
}

#[test]
fn a_slide_in_a_split_phrase_glides_over_its_whole_step() {
    for speed in [3, 8, 11, 24] {
        let step = effect_step(speed, SLIDE);

        let glide_ticks = f64::from(argument(&step, "PSL")) * step.ticks / NEKOMATA_TICKS_PER_STEP;
        assert_near(glide_ticks, f64::from(speed), 1e-6, "glide");
    }
}

#[test]
fn a_drop_in_a_split_phrase_is_an_octave_down_halfway_through_its_step() {
    for speed in [3, 5, 7, 8, 24] {
        let step = effect_step(speed, DROP);

        let semitones_per_nekomata_tick = f64::from(argument(&step, "PBN") as i8) / 16.0;
        let nekomata_ticks = f64::from(speed) / 2.0 * NEKOMATA_TICKS_PER_STEP / step.ticks;
        assert_near(
            semitones_per_nekomata_tick * nekomata_ticks,
            -12.0,
            0.25,
            "bend",
        );
    }
}

#[test]
fn vibrato_in_a_split_phrase_swings_once_every_16_ticks() {
    for speed in [5, 6, 8, 12, 13, 16, 24, 32] {
        let step = effect_step(speed, VIBRATO);

        let cycle = 64.0 / f64::from(argument(&step, "PVB") >> 4);
        let ticks = cycle * step.ticks / NEKOMATA_TICKS_PER_STEP;
        assert_near(ticks, 16.0, 1.8, &format!("cycle at speed {speed}"));
    }
}

#[test]
fn an_arp_in_a_split_phrase_changes_pitch_on_the_trackers_ticks() {
    for (effect, speed, ticks_per_pitch) in [
        (ARP_FAST, 4, 2.0),
        (ARP_SLOW, 4, 4.0),
        (ARP_FAST, 8, 2.0),
        (ARP_SLOW, 8, 4.0),
        (ARP_FAST, 16, 4.0),
        (ARP_SLOW, 16, 8.0),
        (ARP_FAST, 24, 4.0),
        (ARP_SLOW, 24, 8.0),
    ] {
        let mut steps = [24, 28, 31, 28]
            .map(|pitch| with_effect(pitch, effect))
            .to_vec();
        steps.push(with_effect(24, FADE_OUT));

        let steps = timed(&at_speed(speed, &steps));

        let arc = argument(&steps[0], "ARC") & 0xF;
        let ticks = f64::from(arc) * steps[0].ticks / NEKOMATA_TICKS_PER_STEP;
        assert_near(ticks, ticks_per_pitch, 1e-6, &format!("speed {speed}"));
        assert_eq!(onsets(&steps).len(), 2);
    }
}
