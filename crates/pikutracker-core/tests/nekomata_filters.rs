mod nekomata_support;
mod picotron_support;
mod support;

use nekomata_support::instrument::{NekomataInstrument, PartFilter};
use nekomata_support::{Disk, exported, in_game};
use picotron_support::{note, project_playing};
use pikutracker_core::project::{
    CustomInstrument, Filters, InstrumentSound, PhraseId, Project, Step, WAVEFORM_SAMPLES,
    WaveformInstrument,
};
use std::collections::BTreeMap;
use support::wav::Recording;

const SONG: &str = "songs/song.lua";
const TRIANGLE: u8 = 0;
const TILTED_SAW: u8 = 1;
const SAW: u8 = 2;
const SQUARE: u8 = 3;
const PULSE: u8 = 4;
const NOISE: u8 = 6;
const PHASER: u8 = 7;
const BASS: u8 = 9;
const FRAMES_PER_CYCLE: usize = 256;
const LARGEST_ERROR: f64 = 0.02;
const FIRST_WAVE: f64 = 5.0 / 6.0;
const SECOND_WAVE: f64 = 5.0 / 12.0;
const OUTPUT_LEVEL: f64 = 0.9841;
const DAMPEN_CUTOFFS: [(i32, f64); 2] = [(1, 0.82), (2, 0.69)];

type SetFilters = fn(&mut Filters);
type Wave = fn(f64) -> f64;
type DetuneCase = (SetFilters, &'static str, usize, Wave);

fn phrases(phrases: &[(Step, SetFilters)]) -> Project {
    let steps: Vec<[Step; 1]> = phrases.iter().map(|&(step, _)| [step]).collect();
    let numbered: Vec<(u8, &[Step])> = (0..).zip(steps.iter().map(|steps| &steps[..])).collect();
    let rows: Vec<[Option<u8>; 4]> = (0..)
        .take(phrases.len())
        .map(|phrase| [Some(phrase), None, None, None])
        .collect();
    let mut project = project_playing(&numbered, &rows);
    for (phrase, (_, set)) in (0..).zip(phrases) {
        set(project.phrase_mut(PhraseId::new(phrase)).filters_mut());
    }
    project
}

fn instrument(disk: &Disk, name: &str) -> NekomataInstrument {
    disk.instrument(&in_game(&format!("instruments/{name}.lua")))
}

fn recording(disk: &Disk, name: &str) -> Recording {
    let played = instrument(disk, name);
    disk.sample(&in_game(&format!("sfx/{}.wav", played.only_sample().name)))
}

fn sorted(mut names: Vec<String>) -> Vec<String> {
    names.sort();
    names
}

fn assert_plays(recording: &Recording, cycles: usize, wave: impl Fn(f64) -> f64, name: &str) {
    assert_eq!(
        recording.samples.len(),
        cycles * FRAMES_PER_CYCLE,
        "{name}: cycles"
    );
    let mean_error = recording
        .samples
        .iter()
        .enumerate()
        .map(|(frame, &sample)| {
            let expected = OUTPUT_LEVEL * wave(frame as f64 / FRAMES_PER_CYCLE as f64);
            (f64::from(sample) - expected).abs()
        })
        .sum::<f64>()
        / recording.samples.len() as f64;
    assert!(mean_error < LARGEST_ERROR, "{name}: error {mean_error}");
}

fn saw(cycles: f64) -> f64 {
    let turned = (cycles + 0.5).fract();
    (if turned < 0.5 { turned } else { turned - 1.0 }) * 2.0 / 3.0
}

fn buzzed_saw(cycles: f64) -> f64 {
    let lowered = if cycles.floor() % 2.0 == 0.0 {
        1.0 / 8.0
    } else {
        1.0 / 24.0
    };
    saw(cycles) * 0.75 - lowered * 2.0 / 3.0
}

fn buzzed_square(cycles: f64) -> f64 {
    if cycles.fract() < 19.0 / 32.0 {
        -0.25
    } else {
        0.25
    }
}

fn buzzed_pulse(cycles: f64) -> f64 {
    if cycles.fract() < 25.0 / 32.0 {
        -0.25
    } else {
        0.25
    }
}

fn triangle(cycles: f64) -> f64 {
    0.5 - (2.0 * cycles.fract() - 1.0).abs()
}

fn buzzed_tilted_saw(cycles: f64) -> f64 {
    let turn = 15.0 / 16.0;
    let at = cycles.fract();
    if at < turn {
        at / turn - 0.5
    } else {
        (1.0 - at) / (1.0 - turn) - 0.5
    }
}

fn buzz(filters: &mut Filters) {
    filters.set_buzz(true);
}

fn detune_1(filters: &mut Filters) {
    filters.set_detune(1);
}

fn detune_2(filters: &mut Filters) {
    filters.set_detune(2);
}

fn unfiltered(_: &mut Filters) {}

fn dampen_1(filters: &mut Filters) {
    filters.set_dampen(1);
}

#[test]
fn buzz_is_in_the_sample_which_holds_two_cycles_for_the_saw() {
    let cases: [(u8, &str, usize, Wave); 4] = [
        (SAW, "song_saw_buzz", 2, buzzed_saw),
        (SQUARE, "song_square_buzz", 1, buzzed_square),
        (PULSE, "song_pulse_buzz", 1, buzzed_pulse),
        (TILTED_SAW, "song_tilted_saw_buzz", 1, buzzed_tilted_saw),
    ];
    for (built_in, name, cycles, wave) in cases {
        let disk = exported(&phrases(&[(note(12, built_in, 5), buzz)]));

        assert_plays(&recording(&disk, name), cycles, wave, name);
    }
}

#[test]
fn detune_is_in_the_sample_which_holds_the_cycles_its_second_wave_needs() {
    let cases: [(u8, DetuneCase); 4] = [
        (
            SAW,
            (detune_1, "song_saw_detune1", 256, |cycles| {
                FIRST_WAVE * saw(cycles) + SECOND_WAVE * saw(cycles * 255.0 / 256.0)
            }),
        ),
        (
            SAW,
            (detune_2, "song_saw_detune2", 128, |cycles| {
                FIRST_WAVE * saw(cycles) + SECOND_WAVE * saw(cycles * 255.0 / 128.0)
            }),
        ),
        (
            TRIANGLE,
            (detune_1, "song_triangle_detune1", 256, |cycles| {
                FIRST_WAVE * triangle(cycles) + SECOND_WAVE * triangle(cycles * 193.0 / 256.0)
            }),
        ),
        (
            TRIANGLE,
            (detune_2, "song_triangle_detune2", 2, |cycles| {
                FIRST_WAVE * triangle(cycles) + SECOND_WAVE * triangle(cycles * 1.5)
            }),
        ),
    ];
    for (built_in, (set, name, cycles, wave)) in cases {
        let disk = exported(&phrases(&[(note(12, built_in, 5), set)]));

        assert_plays(&recording(&disk, name), cycles, wave, name);
    }
}

#[test]
fn detune_changes_the_second_wave_the_phaser_already_has() {
    let cases: [DetuneCase; 2] = [
        (detune_1, "song_phaser_detune1", 128, |cycles| {
            (2.0 * triangle(cycles) + triangle(cycles * 125.0 / 128.0)) / 3.0
        }),
        (detune_2, "song_phaser_detune2", 64, |cycles| {
            (2.0 * triangle(cycles) + triangle(cycles * 254.0 / 128.0)) / 3.0
        }),
    ];
    for (set, name, cycles, wave) in cases {
        let disk = exported(&phrases(&[(note(12, PHASER, 5), set)]));

        assert_plays(&recording(&disk, name), cycles, wave, name);
    }
}

#[test]
fn a_sample_with_buzz_and_detune_holds_enough_cycles_for_both() {
    let disk = exported(&phrases(&[(note(12, SAW, 5), |filters| {
        buzz(filters);
        detune_1(filters);
    })]));

    assert_plays(
        &recording(&disk, "song_saw_buzz_detune1"),
        512,
        |cycles| FIRST_WAVE * buzzed_saw(cycles) + SECOND_WAVE * buzzed_saw(cycles * 255.0 / 256.0),
        "saw with BUZZ and DETUNE 1",
    );
}

#[test]
fn dampen_is_a_low_pass_filter_on_the_part_and_shares_the_sample() {
    for (level, cutoff) in DAMPEN_CUTOFFS {
        let mut project = phrases(&[(note(12, SAW, 5), unfiltered), (note(12, SAW, 5), buzz)]);
        for phrase in 0..2 {
            let filters = project.phrase_mut(PhraseId::new(phrase)).filters_mut();
            filters.set_dampen(level);
        }

        let disk = exported(&project);

        for (name, sample) in [("saw", "song_saw"), ("saw_buzz", "song_saw_buzz")] {
            let dampened = instrument(&disk, &format!("song_{name}_dampen{level}"));
            assert_eq!(
                dampened.only_part().filter,
                Some(PartFilter {
                    kind: "LOWPASS".to_owned(),
                    cutoff,
                    resonance: 0.0
                })
            );
            assert_eq!(dampened.only_sample().name, sample);
        }
    }
}

#[test]
fn one_instrument_in_phrases_with_different_filters_gets_a_file_for_each() {
    let disk = exported(&phrases(&[
        (note(12, SAW, 5), unfiltered),
        (note(14, SAW, 5), buzz),
        (note(16, SAW, 5), dampen_1),
        (note(17, SAW, 5), buzz),
    ]));

    assert_eq!(
        sorted(disk.written_in("instruments")),
        ["song_saw.lua", "song_saw_buzz.lua", "song_saw_dampen1.lua"]
    );
    assert_eq!(
        sorted(disk.written_in("sfx")),
        ["song_saw.wav", "song_saw_buzz.wav"]
    );
    let song = disk.song(&in_game(SONG));
    assert_eq!(
        song.instruments,
        ["saw", "saw_buzz", "saw_dampen1"]
            .map(|name| (name.to_owned(), format!("song_{name}")))
            .into()
    );
    let played: BTreeMap<&str, Option<&str>> = song
        .phrases
        .iter()
        .map(|(name, phrase)| (name.as_str(), phrase.instrument.as_deref()))
        .collect();
    assert_eq!(
        played,
        BTreeMap::from([
            ("p00", Some("saw")),
            ("p01", Some("saw_buzz")),
            ("p02", Some("saw_dampen1")),
            ("p03", Some("saw_buzz")),
        ])
    );
    assert_eq!(instrument(&disk, "song_saw").only_part().filter, None);
}

#[test]
fn a_filter_that_does_not_change_an_instrument_creates_no_other_file() {
    let every_wave_filter: SetFilters = |filters| {
        buzz(filters);
        detune_2(filters);
        filters.set_reverb(1);
    };
    let silent = note(12, SAW, 0);

    for (step, file) in [
        (note(12, NOISE, 5), "song_noise.lua"),
        (note(12, BASS, 5), "song_inst9_bass.lua"),
        (silent, "song_triangle.lua"),
    ] {
        let mut project = phrases(&[(step, unfiltered), (step, every_wave_filter)]);
        project.set_custom_instrument(BASS, Some(waveform_dampened(0)));

        let disk = exported(&project);

        assert_eq!(disk.written_in("instruments"), [file]);
    }
}

fn waveform_dampened(level: u8) -> CustomInstrument {
    CustomInstrument {
        name: Some("BASS".to_owned()),
        sound: InstrumentSound::Waveform(WaveformInstrument {
            samples: std::array::from_fn(|index| (index as i8 - WAVEFORM_SAMPLES as i8 / 2) * 2),
            dampen: level,
            ..WaveformInstrument::default()
        }),
    }
}

#[test]
fn a_custom_instrument_plays_the_higher_dampen_of_its_own_and_its_phrases() {
    for (own, files) in [
        (
            0,
            vec![
                ("song_inst9_bass", None),
                ("song_inst9_bass_dampen1", Some(1)),
            ],
        ),
        (1, vec![("song_inst9_bass_dampen1", Some(1))]),
        (2, vec![("song_inst9_bass_dampen2", Some(2))]),
    ] {
        let mut project = phrases(&[
            (note(12, BASS, 5), unfiltered),
            (note(12, BASS, 5), dampen_1),
        ]);
        project.set_custom_instrument(BASS, Some(waveform_dampened(own)));

        let disk = exported(&project);

        assert_eq!(disk.written_in("instruments").len(), files.len(), "{own}");
        assert_eq!(disk.written_in("sfx"), ["song_inst9_bass.wav"], "{own}");
        for (name, level) in files {
            let expected = level.map(|level| DAMPEN_CUTOFFS[level - 1].1);
            let filter = instrument(&disk, name).only_part().filter.clone();
            assert_eq!(filter.map(|filter| filter.cutoff), expected, "{own} {name}");
        }
    }
}

#[test]
fn noise_keeps_its_phrases_dampen() {
    let disk = exported(&phrases(&[(note(12, NOISE, 5), dampen_1)]));

    let noise = instrument(&disk, "song_noise_dampen1");

    assert_eq!(
        noise.only_part().filter.as_ref().unwrap().cutoff,
        DAMPEN_CUTOFFS[0].1
    );
}

#[test]
fn the_games_sends_are_never_written() {
    let disk = exported(&phrases(&[(note(12, SAW, 5), |filters| {
        filters.set_reverb(2);
        dampen_1(filters);
    })]));

    assert!(
        !disk
            .written()
            .iter()
            .any(|path| path.ends_with("sends.lua")),
        "{:?}",
        disk.written()
    );
}
