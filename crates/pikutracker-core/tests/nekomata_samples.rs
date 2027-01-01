mod nekomata_support;
mod picotron_support;
mod support;

use nekomata_support::instrument::{NekomataInstrument, Plays};
use nekomata_support::{Disk, GAME, exported, in_game, log_items, nekomata_export_into, opened};
use picotron_support::{fill_steps, note, project_playing};
use pikutracker_core::project::{PhraseId, Project, Step};
use pikutracker_core::synth::{NOTES, Note, SAMPLE_RATE, Sound, Voice};
use std::collections::BTreeMap;
use support::status_line;
use support::wav::Recording;

const SONG: &str = "songs/song.lua";
const MIDDLE_C: i16 = 24;
const MIDDLE_C_CYCLES_PER_SAMPLE: f64 = 777.0 / 65_536.0;
const LOUDEST: u8 = 7;
const SAMPLES_INTO_THE_WAVE_AT_THE_START: usize = 1;
const CROSSFADE_SAMPLES: usize = 64;
const RENDERED_SAMPLES: usize = 40_000;
const LARGEST_ERROR_SHARE: f64 = 0.015;
const LARGEST_LEVEL_ERROR: f64 = 0.04;
const LARGEST_PITCH_ERROR: f64 = 0.0001;
const SAW: u8 = 2;
const NOISE: u8 = 6;
const PHASER: u8 = 7;
const PHASER_CYCLES: usize = 128;
const PHASER_SECOND_WAVE: f64 = 127.0 / 128.0;

const SAMPLED: [(u8, &str); 7] = [
    (0, "triangle"),
    (1, "tilted_saw"),
    (2, "saw"),
    (3, "square"),
    (4, "pulse"),
    (5, "organ"),
    (7, "phaser"),
];

fn playing(steps: &[Step]) -> Project {
    project_playing(&[(0, steps)], &[[Some(0), None, None, None]])
}

fn files_of(disk: &Disk, name: &str) -> (NekomataInstrument, Recording) {
    let instrument = disk.instrument(&in_game(&format!("instruments/song_{name}.lua")));
    let sample = &instrument.only_sample().name;
    let recording = disk.sample(&in_game(&format!("sfx/{sample}.wav")));
    (instrument, recording)
}

fn middle_c_in_the_tracker(instrument: u8) -> Vec<f64> {
    let held = Note {
        pitch: MIDDLE_C,
        instrument,
        volume: LOUDEST,
        ..Note::default()
    };
    let mut voice = Voice::new();
    voice.play(
        Sound {
            notes: [held; NOTES],
            speed: u8::MAX,
            ..Sound::default()
        },
        0,
    );
    (0..RENDERED_SAMPLES)
        .map(|_| f64::from(voice.next_sample()))
        .skip(CROSSFADE_SAMPLES)
        .collect()
}

fn middle_c_in_nekomata(instrument: &NekomataInstrument, recording: &Recording) -> Vec<f64> {
    let frames = &recording.samples;
    let step = f64::from(recording.rate) / f64::from(SAMPLE_RATE);
    (CROSSFADE_SAMPLES..RENDERED_SAMPLES)
        .map(|index| {
            let position =
                (index + SAMPLES_INTO_THE_WAVE_AT_THE_START) as f64 * step % frames.len() as f64;
            let frame = position as usize;
            let here = f64::from(frames[frame]);
            let next = f64::from(frames[(frame + 1) % frames.len()]);
            instrument.level() * (here + (next - here) * position.fract())
        })
        .collect()
}

fn energy(samples: impl IntoIterator<Item = f64>) -> f64 {
    samples.into_iter().map(|sample| sample * sample).sum()
}

fn error_share(heard: &[f64], expected: &[f64]) -> f64 {
    let errors = heard.iter().zip(expected).map(|(a, b)| a - b);
    energy(errors) / energy(expected.iter().copied())
}

#[test]
fn each_sampled_built_in_instrument_loops_the_wave_the_tracker_plays() {
    for (instrument, name) in SAMPLED {
        if instrument == PHASER {
            continue;
        }
        let disk = exported(&playing(&[note(12, instrument, 5)]));

        let (file, recording) = files_of(&disk, name);

        let error = error_share(
            &middle_c_in_nekomata(&file, &recording),
            &middle_c_in_the_tracker(instrument),
        );
        assert!(error < LARGEST_ERROR_SHARE, "{name}: error share {error}");
        let sample = file.only_sample();
        assert_eq!(sample.play_mode, "FORWARD_LOOP", "{name}");
        assert_eq!(
            (sample.start, sample.loop_start, sample.length),
            (0.0, 0.0, 1.0)
        );
        assert_eq!(sample.slices, None, "{name}");
    }
}

fn cycles_held(recording: &Recording) -> f64 {
    let middle_c_hertz = MIDDLE_C_CYCLES_PER_SAMPLE * f64::from(SAMPLE_RATE);
    recording.samples.len() as f64 / f64::from(recording.rate) * middle_c_hertz
}

#[test]
fn each_sample_holds_whole_cycles_at_the_rate_that_plays_c4_at_pico_8s_pitch() {
    for (instrument, name) in SAMPLED {
        let disk = exported(&playing(&[note(12, instrument, 5)]));

        let (_, recording) = files_of(&disk, name);

        let expected = if instrument == PHASER {
            PHASER_CYCLES as f64
        } else {
            1.0
        };
        let cycles = cycles_held(&recording);
        assert!(
            (cycles / expected - 1.0).abs() < LARGEST_PITCH_ERROR,
            "{name}: {cycles} cycles"
        );
    }
}

fn triangle(cycles: f64) -> f64 {
    1.0 - (4.0 * cycles.fract() - 2.0).abs()
}

#[test]
fn the_phaser_sample_moves_its_second_wave_once_through_the_main_wave() {
    let disk = exported(&playing(&[note(12, PHASER, 5)]));

    let (file, recording) = files_of(&disk, "phaser");

    let frames_per_cycle = (recording.samples.len() / PHASER_CYCLES) as f64;
    let expected: Vec<f64> = (0..recording.samples.len())
        .map(|frame| {
            let cycles = frame as f64 / frames_per_cycle;
            (2.0 * triangle(cycles) + triangle(cycles * PHASER_SECOND_WAVE)) / 6.0
        })
        .collect();
    let heard: Vec<f64> = recording
        .samples
        .iter()
        .map(|&sample| file.level() * f64::from(sample))
        .collect();
    let error = error_share(&heard, &expected);
    assert!(error < LARGEST_ERROR_SHARE, "error share {error}");
}

fn loudness(samples: &[f64]) -> f64 {
    (energy(samples.iter().copied()) / samples.len() as f64).sqrt()
}

#[test]
fn each_sampled_built_in_instrument_is_as_loud_as_in_the_tracker() {
    for (instrument, name) in SAMPLED {
        let disk = exported(&playing(&[note(12, instrument, 5)]));

        let (file, recording) = files_of(&disk, name);

        let heard = loudness(&middle_c_in_nekomata(&file, &recording));
        let expected = loudness(&middle_c_in_the_tracker(instrument));
        assert!(
            (heard / expected - 1.0).abs() < LARGEST_LEVEL_ERROR,
            "{name}: {heard} against {expected}"
        );
    }
}

#[test]
fn each_instrument_played_gets_one_sample_and_one_instrument_file_and_the_others_none() {
    let steps = SAMPLED.map(|(instrument, _)| note(12, instrument, 5));
    let disk = exported(&playing(&steps));
    let names = |extension: &str| -> Vec<String> {
        let mut names: Vec<String> = SAMPLED
            .iter()
            .map(|(_, name)| format!("song_{name}.{extension}"))
            .collect();
        names.sort();
        names
    };
    let sorted = |mut names: Vec<String>| {
        names.sort();
        names
    };

    assert_eq!(sorted(disk.written_in("sfx")), names("wav"));
    assert_eq!(sorted(disk.written_in("instruments")), names("lua"));

    let only_saw = exported(&playing(&[note(12, SAW, 5), note(19, SAW, 3)]));

    assert_eq!(only_saw.written_in("sfx"), ["song_saw.wav"]);
    assert_eq!(only_saw.written_in("instruments"), ["song_saw.lua"]);
    assert_eq!(
        only_saw.song(&in_game(SONG)).instruments,
        BTreeMap::from([("saw".to_owned(), "song_saw".to_owned())])
    );
}

#[test]
fn noise_keeps_its_synth_model_and_gets_no_sample() {
    let disk = exported(&playing(&[note(12, NOISE, 5)]));

    let noise = disk.instrument(&in_game("instruments/song_noise.lua"));

    assert_eq!(noise.only_part().plays, Plays::Model("PARTICLE".to_owned()));
    assert!(disk.written_in("sfx").is_empty());
}

#[test]
fn sample_names_carry_the_project_file_name_made_lowercase_and_safe() {
    let mut disk = Disk::nekomata_project();
    let project = playing(&[note(12, SAW, 5)]);
    let mut app = opened(&project, "My Song-2.ptrk", &mut disk);

    nekomata_export_into(&mut app, &mut disk, GAME);

    let saw = disk.instrument(&in_game("instruments/my_song_2_saw.lua"));
    assert_eq!(saw.only_sample().name, "my_song_2_saw");
    disk.sample(&in_game("sfx/my_song_2_saw.wav"));
}

#[test]
fn every_export_rewrites_the_samples_and_keeps_the_instrument_files() {
    let mut disk = Disk::nekomata_project();
    let project = playing(&[note(12, SAW, 5)]);
    let mut app = opened(&project, "song.ptrk", &mut disk);
    nekomata_export_into(&mut app, &mut disk, GAME);

    nekomata_export_into(&mut app, &mut disk, GAME);

    assert_eq!(disk.written_in("sfx"), ["song_saw.wav", "song_saw.wav"]);
    assert_eq!(disk.written_in("instruments"), ["song_saw.lua"]);
}

#[test]
fn a_sample_that_cannot_be_written_is_shown_in_the_log_with_its_path_and_reason() {
    let sample = in_game("sfx/song_saw.wav");
    let mut disk = Disk::nekomata_project().failing_to_write(&sample, "permission denied");
    let mut app = opened(&playing(&[note(12, SAW, 5)]), "song.ptrk", &mut disk);

    nekomata_export_into(&mut app, &mut disk, GAME);

    let failure = format!("CANNOT EXPORT TO {}: PERMISSION DENIED", sample.display());
    assert!(
        status_line(&app).starts_with(&format!("! {failure}")),
        "{}",
        status_line(&app)
    );
    let without_line_breaks = |text: &str| text.replace(' ', "");
    let logged: Vec<String> = log_items(&mut app)
        .iter()
        .map(|item| without_line_breaks(item))
        .collect();
    assert_eq!(logged, [without_line_breaks(&failure)]);
}

#[test]
fn a_loose_phrase_plays_the_same_sampled_instruments_as_a_tune() {
    let mut project = Project::new();
    let phrase = project.phrase_mut(PhraseId::new(3));
    fill_steps(phrase, &[note(12, SAW, 5)]);

    let loose = exported(&project);

    let tune = exported(&playing(&[note(12, SAW, 5)]));
    assert_eq!(files_of(&loose, "saw"), files_of(&tune, "saw"));
    assert_eq!(
        loose
            .song(&in_game("songs/song_p03.lua"))
            .instruments
            .values()
            .collect::<Vec<_>>(),
        ["song_saw"]
    );
}
