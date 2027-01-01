mod nekomata_support;
mod picotron_support;
mod support;

use nekomata_support::slices::{CROSSFADE_SAMPLES, SLICES, assert_plays, filled_pitches, slice};
use nekomata_support::song::{NekomataStep, TIE};
use nekomata_support::{Disk, GAME, exported, in_game, log_items, nekomata_export_into, opened};
use picotron_support::{note, project_playing};
use pikutracker_core::player::PlayTarget;
use pikutracker_core::project::{ChainEntry, ChainId, Filters, PhraseId, Project, Step};
use pikutracker_core::synth::{SAMPLE_RATE, SAMPLES_PER_TICK};
use support::render_play;

const SAMPLE: &str = "sfx/song_noise_noiz.wav";
const INSTRUMENT: &str = "instruments/song_noise_noiz.lua";
const SAW: u8 = 2;
const NOISE: u8 = 6;
const LOUDEST: u8 = 7;
const SPEED: u8 = 16;
const SLIDE: u8 = 1;
const VIBRATO: u8 = 2;
const DROP: u8 = 3;
const FADE_IN: u8 = 4;
const FADE_OUT: u8 = 5;
const ARP_FAST: u8 = 6;
const ARP_SLOW: u8 = 7;
const NOIZ_HOLD_PITCH: u8 = 64;
const PHRASE: PhraseId = PhraseId::new(0);

fn noise(pitch: u8, effect: u8) -> Step {
    Step::new(pitch, NOISE, LOUDEST, effect).unwrap()
}

fn with_filters(steps: &[Step], set: impl Fn(&mut Filters)) -> Project {
    let mut project = project_playing(&[(0, steps)], &[[Some(0), None, None, None]]);
    let phrase = project.phrase_mut(PHRASE);
    phrase.set_length(steps.len() as i32);
    phrase.set_speed(SPEED.into());
    set(phrase.filters_mut());
    project
}

fn with_noiz(steps: &[Step]) -> Project {
    with_filters(steps, |filters| filters.set_noiz(true))
}

fn transposed(mut project: Project, semitones: i32) -> Project {
    let mut entry = ChainEntry::new(PHRASE);
    entry.set_transpose(semitones);
    *project.chain_mut(ChainId::new(0)).entry_mut(1) = Some(entry);
    project
}

fn samples_in(steps: usize) -> usize {
    steps * usize::from(SPEED) * SAMPLES_PER_TICK as usize
}

fn in_the_tracker(project: Project, transpose: i8, steps: usize) -> Vec<f32> {
    render_play(
        project,
        PlayTarget::Phrase {
            phrase: PHRASE,
            transpose,
            from_step: 0,
        },
        samples_in(steps),
    )
}

fn longest_level_held_in_each_step(heard: &[f32]) -> Vec<usize> {
    heard
        .chunks(samples_in(1))
        .map(|step| {
            step.chunk_by(|sample, next| sample == next)
                .map(<[f32]>::len)
                .max()
                .unwrap()
        })
        .collect()
}

fn nekomata_steps(disk: &Disk) -> Vec<NekomataStep> {
    disk.song(&in_game("songs/song.lua"))
        .phrase_at(0, 0)
        .unwrap()
        .steps
        .clone()
}

fn tokens(disk: &Disk) -> Vec<String> {
    nekomata_steps(disk)
        .into_iter()
        .map(|step| step.note)
        .collect()
}

fn exported_with_log(project: &Project) -> (Disk, Vec<String>) {
    let mut disk = Disk::nekomata_project();
    let mut app = opened(project, "song.ptrk", &mut disk);
    nekomata_export_into(&mut app, &mut disk, GAME);
    (disk, log_items(&mut app))
}

#[test]
fn each_filled_slice_holds_the_trackers_noiz_noise_at_its_pitch() {
    let project = transposed(with_noiz(&[noise(12, 0), noise(20, 0)]), -15);

    let recording = exported(&project).sample(&in_game(SAMPLE));

    assert_eq!(recording.rate, SAMPLE_RATE);
    assert_eq!(filled_pitches(&recording), (-3..=20).collect::<Vec<_>>());
    for (pitch, transpose) in [(12, -15), (12, 0), (16, 0), (20, 0)] {
        assert_plays(
            slice(&recording, i32::from(pitch) + i32::from(transpose)),
            &in_the_tracker(with_noiz(&[noise(pitch, 0)]), transpose, 1),
        );
    }
}

#[test]
fn a_slice_lasts_as_long_as_the_longest_note_held() {
    let held = [
        noise(30, 0),
        note(30, NOISE, 3),
        noise(30, 0),
        noise(40, 0),
        note(50, SAW, 5),
    ];

    let disk = exported(&with_noiz(&held));

    let recording = disk.sample(&in_game(SAMPLE));
    assert_eq!(
        recording.samples.len() / SLICES,
        samples_in(3) + CROSSFADE_SAMPLES
    );
    assert_plays(
        slice(&recording, 30),
        &in_the_tracker(with_noiz(&[noise(30, 0); 3]), 0, 3),
    );
    assert_eq!(tokens(&disk), ["F#4", TIE, TIE, "E5", "D6"]);
}

#[test]
fn the_instrument_plays_the_slice_of_its_note_once_at_the_synths_level() {
    let disk = exported(&with_noiz(&[noise(30, 0)]));

    let instrument = disk.instrument(&in_game(INSTRUMENT));

    let sample = instrument.only_sample();
    assert_eq!(sample.name, "song_noise_noiz");
    assert_eq!(sample.slices, Some(88));
    assert_eq!(sample.play_mode, "FORWARD");
    assert!((instrument.level() - 1.0).abs() < f64::EPSILON);
    assert_eq!(instrument.only_part().filter, None);
    assert_eq!(disk.written_in("sfx"), ["song_noise_noiz.wav"]);
}

#[test]
fn noiz_with_dampen_shares_the_sample_and_filters_it_on_the_part() {
    let disk = exported(&with_filters(&[noise(30, 0)], |filters| {
        filters.set_noiz(true);
        filters.set_dampen(2);
    }));

    assert_eq!(disk.written_in("sfx"), ["song_noise_noiz.wav"]);
    let instrument = disk.instrument(&in_game("instruments/song_noise_noiz_dampen2.lua"));
    assert_eq!(instrument.only_sample().name, "song_noise_noiz");
    assert_eq!(
        instrument.only_part().filter.as_ref().unwrap().kind,
        "LOWPASS"
    );
}

#[test]
fn noiz_noise_is_as_loud_at_every_pitch_and_written_once_for_all_its_transposes() {
    let project = transposed(with_noiz(&[noise(10, 0), noise(50, 0)]), 7);

    let song = exported(&project).song(&in_game("songs/song.lua"));

    let volumes: Vec<f64> = song
        .played_steps(0, 0)
        .iter()
        .map(|step| step.volume)
        .collect();
    assert_eq!(volumes, [1.0, 1.0]);
    assert_eq!(song.phrases.len(), 1);
}

#[test]
fn noiz_is_not_a_loss() {
    let (_, log) = exported_with_log(&with_noiz(&[noise(30, 0), note(20, SAW, 5)]));

    assert_eq!(log, Vec::<String>::new());
}

#[test]
fn a_note_held_into_a_phrase_loop_goes_on_in_the_first_pass_and_starts_its_slice_again_on_each_repeat()
 {
    let mut project = with_noiz(&[noise(30, 0); 6]);
    project.phrase_mut(PHRASE).set_loop(2, 6);

    let disk = exported(&project);

    assert_eq!(tokens(&disk), ["F#4", TIE, TIE, TIE, TIE, TIE, "F#4"]);
}

#[test]
fn effects_on_pitch_change_nothing_on_noiz_noise_as_in_the_tracker() {
    let pitches = [30, 40, 35, 50];
    let plain = pitches.map(|pitch| noise(pitch, 0));
    let steps_plain = nekomata_steps(&exported(&with_noiz(&plain)));

    for effect in [VIBRATO, DROP, ARP_FAST, ARP_SLOW] {
        let bent = pitches.map(|pitch| noise(pitch, effect));
        assert_eq!(
            longest_level_held_in_each_step(&in_the_tracker(with_noiz(&bent), 0, pitches.len())),
            pitches.map(|pitch| usize::from(NOIZ_HOLD_PITCH - pitch)),
            "{effect}"
        );

        let (disk, log) = exported_with_log(&with_noiz(&bent));

        assert_eq!(nekomata_steps(&disk), steps_plain, "{effect}");
        assert_eq!(log, Vec::<String>::new(), "{effect}");
    }
}

#[test]
fn the_pitches_of_an_arpeggio_that_noiz_ignores_are_not_filled() {
    let steps = [
        noise(30, ARP_FAST),
        note(50, SAW, 5),
        note(10, SAW, 5),
        note(50, SAW, 5),
    ];

    let recording = exported(&with_noiz(&steps)).sample(&in_game(SAMPLE));

    assert_eq!(filled_pitches(&recording), [30]);
}

#[test]
fn fades_and_drops_on_one_pitch_go_on_with_the_same_noise_as_in_the_tracker() {
    let steps = [
        noise(30, FADE_IN),
        noise(30, DROP),
        noise(30, FADE_OUT),
        noise(30, FADE_IN),
    ];

    let disk = exported(&with_noiz(&steps));

    let notes: Vec<String> = tokens(&disk)
        .into_iter()
        .filter(|token| token != TIE)
        .collect();
    assert_eq!(notes, ["F#4"]);
    assert_eq!(
        disk.sample(&in_game(SAMPLE)).samples.len() / SLICES,
        samples_in(4) + CROSSFADE_SAMPLES
    );
}

#[test]
fn a_slide_into_noiz_noise_is_a_new_note_and_no_loss_since_the_tracker_does_not_glide() {
    let steps = [noise(30, 0), noise(40, SLIDE), noise(40, SLIDE)];
    assert_eq!(
        longest_level_held_in_each_step(&in_the_tracker(with_noiz(&steps), 0, steps.len())),
        [30, 40, 40].map(|pitch| usize::from(NOIZ_HOLD_PITCH - pitch))
    );

    let (disk, log) = exported_with_log(&with_noiz(&steps));

    assert_eq!(tokens(&disk), ["F#4", "E5", TIE]);
    for step in nekomata_steps(&disk) {
        assert!(
            !step
                .commands
                .iter()
                .any(|command| command.starts_with("PSL")),
            "{step:?}"
        );
    }
    assert_eq!(log, Vec::<String>::new());
}
