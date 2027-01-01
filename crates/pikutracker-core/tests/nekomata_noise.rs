mod nekomata_support;
mod picotron_support;
mod support;

use nekomata_support::instrument::NekomataInstrument;
use nekomata_support::song::{NekomataSong, PlayedStep, TimedStep};
use nekomata_support::{Disk, exported, in_game};
use picotron_support::{note, project_playing};
use pikutracker_core::project::{
    ChainEntry, ChainId, CustomInstrument, InstrumentSound, PhraseId, Project, SfxInstrument, Step,
};
use pikutracker_core::synth::{NOTES, Note, SAMPLE_RATE, SAMPLES_PER_TICK, Sound, Voice};
use support::wav::Recording;

const SONG: &str = "songs/song.lua";
const MIDDLE_C: i32 = 24;
const HIGHEST_PITCH: u8 = 63;
const LOUDEST: u8 = 7;
const SAW: u8 = 2;
const NOISE: u8 = 6;
const FIRST_CUSTOM: u8 = 8;
const SLIDE: u8 = 1;
const VIBRATO: u8 = 2;
const DROP: u8 = 3;
const ARP_FAST: u8 = 6;
const ARP_SLOW: u8 = 7;
const SHORTEST_UNHEARD_REPEAT_SECONDS: f64 = 1.0;
const CROSSFADE_SAMPLES: usize = 64;
const RENDERED_SAMPLES: usize = 60_000;
const LARGEST_LEVEL_ERROR_DB: f64 = 0.5;
const LARGEST_DROP_ERROR_DB: f64 = 0.75;
const LARGEST_BAND_ERROR_DB: f64 = 1.5;
const BAND_BLOCK: usize = 512;
const BANDS: [std::ops::Range<usize>; 5] = [6..12, 12..24, 24..48, 48..96, 96..180];

fn playing(steps: &[Step]) -> Project {
    project_playing(&[(0, steps)], &[[Some(0), None, None, None]])
}

fn noise_files(disk: &Disk) -> (NekomataInstrument, Recording) {
    let instrument = disk.instrument(&in_game("instruments/song_noise.lua"));
    let sample = &instrument.only_sample().name;
    let recording = disk.sample(&in_game(&format!("sfx/{sample}.wav")));
    (instrument, recording)
}

fn speed_at(pitch: i32) -> f64 {
    f64::from(pitch - MIDDLE_C).div_euclid(12.0).exp2()
        * (f64::from((pitch - MIDDLE_C).rem_euclid(12)) / 12.0).exp2()
}

fn in_the_tracker(pitch: i32) -> Vec<f64> {
    let held = Note {
        pitch: pitch as i16,
        instrument: NOISE,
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

fn in_nekomata(
    instrument: &NekomataInstrument,
    recording: &Recording,
    volume: f64,
    pitch: i32,
) -> Vec<f64> {
    let frames = &recording.samples;
    let step = f64::from(recording.rate) / f64::from(SAMPLE_RATE) * speed_at(pitch);
    let level = instrument.level() * volume;
    (0..RENDERED_SAMPLES)
        .map(|index| {
            let position = index as f64 * step % frames.len() as f64;
            let frame = position as usize;
            let here = f64::from(frames[frame]);
            let next = f64::from(frames[(frame + 1) % frames.len()]);
            level * (here + (next - here) * position.fract())
        })
        .collect()
}

fn loudness(samples: &[f64]) -> f64 {
    (samples.iter().map(|sample| sample * sample).sum::<f64>() / samples.len() as f64).sqrt()
}

fn decibels(heard: f64, expected: f64) -> f64 {
    20.0 * (heard / expected).log10()
}

fn bin_power(block: &[f64], bin: usize) -> f64 {
    let turn = std::f64::consts::TAU / block.len() as f64;
    let (mut real, mut imaginary) = (0.0, 0.0);
    for (index, sample) in block.iter().enumerate() {
        let window = 1.0 - (turn * index as f64).cos();
        let angle = turn * (index * bin) as f64;
        real += sample * window * angle.cos();
        imaginary += sample * window * angle.sin();
    }
    real * real + imaginary * imaginary
}

fn band_loudness(samples: &[f64]) -> Vec<f64> {
    BANDS
        .map(|band| {
            samples
                .as_chunks::<BAND_BLOCK>()
                .0
                .iter()
                .flat_map(|block| band.clone().step_by(3).map(|bin| bin_power(block, bin)))
                .sum::<f64>()
                .sqrt()
        })
        .to_vec()
}

fn assert_as_loud(heard: &[f64], expected: &[f64], what: &str) {
    let error = decibels(loudness(heard), loudness(expected));
    assert!(error.abs() < LARGEST_LEVEL_ERROR_DB, "{what}: {error} dB");
}

fn song(disk: &Disk) -> NekomataSong {
    disk.song(&in_game(SONG))
}

fn sounding(disk: &Disk, row: usize) -> Vec<PlayedStep> {
    let mut steps = song(disk).played_steps(row, 0);
    steps.retain(|step| step.note != "-");
    steps
}

#[test]
fn noise_plays_a_looping_sample_too_long_for_its_repeat_to_be_heard() {
    let disk = exported(&playing(&[note(36, NOISE, 5)]));

    let (instrument, recording) = noise_files(&disk);

    assert_eq!(instrument.only_sample().play_mode, "FORWARD_LOOP");
    let seconds_at_middle_c = recording.samples.len() as f64 / f64::from(recording.rate);
    let shortest_repeat = seconds_at_middle_c / speed_at(i32::from(HIGHEST_PITCH));
    assert!(
        shortest_repeat >= SHORTEST_UNHEARD_REPEAT_SECONDS,
        "{shortest_repeat} s"
    );
    let largest_move = recording
        .samples
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).abs())
        .fold(0.0, f32::max);
    let seam = (recording.samples[0] - recording.samples.last().unwrap()).abs();
    assert!(seam <= largest_move, "{seam} against {largest_move}");
}

#[test]
fn noise_is_as_bright_at_each_pitch_as_in_the_tracker() {
    for pitch in [12, 24, 36, 48, 60] {
        let disk = exported(&playing(&[note(pitch, NOISE, LOUDEST)]));
        let (instrument, recording) = noise_files(&disk);
        let pitch = i32::from(pitch);

        let heard = band_loudness(&in_nekomata(&instrument, &recording, 1.0, pitch));
        let expected = band_loudness(&in_the_tracker(pitch));

        let errors: Vec<f64> = heard
            .iter()
            .zip(&expected)
            .map(|(&heard, &expected)| decibels(heard, expected))
            .collect();
        let mean = errors.iter().sum::<f64>() / errors.len() as f64;
        assert!(
            errors
                .iter()
                .all(|error| (error - mean).abs() < LARGEST_BAND_ERROR_DB),
            "pitch {pitch}: {errors:?}"
        );
    }
}

#[test]
fn each_noise_note_is_as_loud_as_the_trackers_at_its_pitch() {
    let pitches = [0, 12, 24, 36, 48, HIGHEST_PITCH];
    let disk = exported(&playing(&pitches.map(|pitch| note(pitch, NOISE, LOUDEST))));
    let (instrument, recording) = noise_files(&disk);

    for (step, pitch) in sounding(&disk, 0).iter().zip(pitches) {
        let pitch = i32::from(pitch);
        assert_as_loud(
            &in_nekomata(&instrument, &recording, step.volume, pitch),
            &in_the_tracker(pitch),
            &format!("pitch {pitch}"),
        );
    }
}

#[test]
fn a_noise_notes_own_volume_still_counts() {
    let disk = exported(&playing(&[
        note(36, NOISE, LOUDEST),
        note(36, NOISE, 1),
        note(36, SAW, LOUDEST),
    ]));

    let steps = sounding(&disk, 0);

    assert!((steps[1].volume * 7.0 - steps[0].volume).abs() < 1e-9);
    assert!((steps[2].volume - 1.0).abs() < 1e-9);
}

fn playing_transposed(steps: &[Step], transposes: &[i32]) -> Project {
    let mut project = playing(steps);
    for (row, &semitones) in transposes.iter().enumerate() {
        let mut entry = ChainEntry::new(PhraseId::new(0));
        entry.set_transpose(semitones);
        *project.chain_mut(ChainId::new(0)).entry_mut(row) = Some(entry);
    }
    project
}

#[test]
fn a_noise_phrase_is_as_loud_at_each_transpose_as_in_the_tracker() {
    let transposes = [0, 20, -12, 20];
    let disk = exported(&playing_transposed(
        &[note(24, NOISE, LOUDEST)],
        &transposes,
    ));
    let (instrument, recording) = noise_files(&disk);

    let song = song(&disk);
    for (row, transpose) in transposes.into_iter().enumerate() {
        assert_eq!(song.entries(row, 0).unwrap()[0].transpose, transpose);
        let pitch = 24 + transpose;
        assert_as_loud(
            &in_nekomata(
                &instrument,
                &recording,
                sounding(&disk, row)[0].volume,
                pitch,
            ),
            &in_the_tracker(pitch),
            &format!("transpose {transpose}"),
        );
    }
    assert_eq!(song.phrases.len(), 3);
}

#[test]
fn a_phrase_without_heard_noise_is_written_once_for_all_its_transposes() {
    let disk = exported(&playing_transposed(
        &[note(24, SAW, LOUDEST), note(24, NOISE, 0)],
        &[0, 12, -12],
    ));

    assert_eq!(song(&disk).phrases.keys().collect::<Vec<_>>(), ["p00"]);
}

#[test]
fn a_cut_noise_phrase_keeps_its_length_and_level_at_each_transpose() {
    let transposes = [-12, 20];
    let mut project = playing_transposed(&[note(24, NOISE, LOUDEST)], &transposes);
    project.phrase_mut(PhraseId::new(0)).set_loop(0, 16);
    let short = PhraseId::new(1);
    project.phrase_mut(short).set_length(10);
    for row in 0..transposes.len() {
        *project.chain_mut(ChainId::new(1)).entry_mut(row) = Some(ChainEntry::new(short));
    }
    project.set_song_cell(0, 1, Some(ChainId::new(1)));

    let disk = exported(&project);

    let (instrument, recording) = noise_files(&disk);
    for (row, transpose) in transposes.into_iter().enumerate() {
        assert_eq!(song(&disk).phrase_at(row, 0).unwrap().steps.len(), 10);
        let pitch = 24 + transpose;
        let volume = sounding(&disk, row)[0].volume;
        assert_as_loud(
            &in_nekomata(&instrument, &recording, volume, pitch),
            &in_the_tracker(pitch),
            &format!("transpose {transpose}"),
        );
    }
}

#[test]
fn slides_vibrato_and_drops_are_written_on_noise() {
    let with_effect = |pitch, effect| Step::new(pitch, NOISE, LOUDEST, effect).unwrap();
    let disk = exported(&playing(&[
        note(24, NOISE, LOUDEST),
        with_effect(36, SLIDE),
        with_effect(40, VIBRATO),
        with_effect(48, DROP),
    ]));

    let song = song(&disk);
    let steps = &song.phrase_at(0, 0).unwrap().steps;

    for (step, (note, command)) in
        steps[1..]
            .iter()
            .zip([("C5", "PSL"), ("E5", "PVB"), ("C6", "PBN")])
    {
        assert_eq!(step.note, note);
        assert!(step.commands[0].starts_with(command), "{step:?}");
    }
}

fn held_in_the_tracker(pitch: u8, effect: u8) -> Vec<f64> {
    let mut sound = Sound {
        speed: u8::MAX,
        ..Sound::default()
    };
    sound.notes[0] = Note {
        pitch: i16::from(pitch),
        instrument: NOISE,
        volume: LOUDEST,
        effect,
        ..Note::default()
    };
    let mut voice = Voice::new();
    voice.play(sound, 0);
    (0..usize::from(u8::MAX) * SAMPLES_PER_TICK as usize)
        .map(|_| f64::from(voice.next_sample()))
        .collect()
}

#[test]
fn a_noise_drop_gets_quieter_by_as_much_as_the_trackers() {
    for pitch in [12, 36, 60] {
        let drop = Step::new(pitch, NOISE, LOUDEST, DROP).unwrap();
        let disk = exported(&playing(&[note(pitch, NOISE, LOUDEST), drop]));

        let steps = sounding(&disk, 0);

        let expected = decibels(
            loudness(&held_in_the_tracker(pitch, DROP)),
            loudness(&held_in_the_tracker(pitch, 0)),
        );
        let heard = decibels(steps[1].volume, steps[0].volume);
        assert!(
            (heard - expected).abs() < LARGEST_DROP_ERROR_DB,
            "pitch {pitch}: {heard} against {expected} dB"
        );
    }
}

#[test]
fn an_sfx_instrument_that_starts_with_noise_plays_the_noise_sample() {
    let mut project = playing(&[note(36, FIRST_CUSTOM, 5)]);
    project.set_custom_instrument(
        FIRST_CUSTOM,
        Some(CustomInstrument {
            name: None,
            sound: InstrumentSound::Sfx(SfxInstrument {
                steps: vec![note(24, NOISE, 5)],
                ..SfxInstrument::default()
            }),
        }),
    );

    let disk = exported(&project);

    let instrument = disk.instrument(&in_game("instruments/song_inst8.lua"));
    assert_eq!(instrument.only_sample().name, "song_noise");
    assert_eq!(disk.written_in("sfx"), ["song_noise.wav"]);
    let noise = exported(&playing(&[note(36, NOISE, 5)]));
    assert_eq!(sounding(&disk, 0)[0].volume, sounding(&noise, 0)[0].volume);
}

fn noise_arpeggio(effect: u8, pitches: [u8; 4]) -> Vec<Step> {
    pitches
        .map(|pitch| Step::new(pitch, NOISE, LOUDEST, effect).unwrap())
        .to_vec()
}

fn assert_follows_pitch_through_an_arpeggio(
    timed: &[TimedStep],
    pitch_at: impl Fn(usize) -> i32,
    what: &str,
) {
    let loudest = loudness(&in_the_tracker(i32::from(HIGHEST_PITCH)));
    for step in timed {
        let pitch = pitch_at((step.tick + 0.5) as usize);
        let expected = decibels(loudness(&in_the_tracker(pitch)), loudest);
        let error = decibels(step.volume, 1.0) - expected;
        assert!(
            error.abs() < LARGEST_LEVEL_ERROR_DB,
            "{what}, pitch {pitch}: {error} dB at {step:?}"
        );
        assert!(
            step.commands
                .iter()
                .all(|command| !command.starts_with("ARP")),
            "{what}: {step:?}"
        );
    }
}

#[test]
fn each_pitch_of_a_noise_arpeggio_is_as_loud_as_the_trackers_at_each_transpose() {
    let transposes = [0, 12, -12];
    for (speed, pitches) in [
        (16, [24, 31, 36, 48]),
        (12, [24, 28, 36, 28]),
        (1, [24, 28, 36, 28]),
    ] {
        let mut steps = noise_arpeggio(ARP_FAST, pitches);
        steps.extend(noise_arpeggio(ARP_SLOW, pitches));
        let mut project = playing_transposed(&steps, &transposes);
        let phrase = project.phrase_mut(PhraseId::new(0));
        phrase.set_speed(speed);
        phrase.set_length(8);
        let speed = speed as usize;

        let song = song(&exported(&project));

        let (fast, slow) = if speed > 8 { (4, 8) } else { (2, 4) };
        for (row, transpose) in transposes.into_iter().enumerate() {
            assert_follows_pitch_through_an_arpeggio(
                &song.timed_steps(row, 0),
                |tick| {
                    let ticks_per_pitch = if tick < 4 * speed { fast } else { slow };
                    i32::from(pitches[tick / ticks_per_pitch % 4]) + transpose
                },
                &format!("speed {speed}, transpose {transpose}"),
            );
        }
    }
}

#[test]
fn a_cut_noise_arpeggio_is_as_loud_as_the_trackers_at_each_transpose() {
    let pitches = [24, 31, 36, 48];
    let transposes = [-12, 12];
    let mut project = playing_transposed(&noise_arpeggio(ARP_FAST, pitches), &transposes);
    project.phrase_mut(PhraseId::new(0)).set_speed(16);
    project.phrase_mut(PhraseId::new(0)).set_loop(0, 4);
    let short = PhraseId::new(1);
    project.phrase_mut(short).set_speed(1);
    project.phrase_mut(short).set_length(26);
    for row in 0..transposes.len() {
        *project.chain_mut(ChainId::new(1)).entry_mut(row) = Some(ChainEntry::new(short));
    }
    project.set_song_cell(0, 1, Some(ChainId::new(1)));

    let song = song(&exported(&project));

    for (row, transpose) in transposes.into_iter().enumerate() {
        assert!((song.row_ticks(row) - 26.0).abs() < 1e-6);
        let timed = song.timed_steps(row, 0);
        assert_eq!(timed.len(), 7);
        assert_follows_pitch_through_an_arpeggio(
            &timed,
            |tick| i32::from(pitches[tick / 4 % 4]) + transpose,
            &format!("transpose {transpose}"),
        );
    }
}

#[test]
fn dampened_noise_filters_the_noise_sample_and_still_follows_pitch() {
    let steps = [12, 24, 48].map(|pitch| note(pitch, NOISE, LOUDEST));
    let transposes = [0, 12];
    let plain = exported(&playing_transposed(&steps, &transposes));
    for (dampen, cutoff) in [(1, 0.82), (2, 0.69)] {
        let mut project = playing_transposed(&steps, &transposes);
        let filters = project.phrase_mut(PhraseId::new(0)).filters_mut();
        filters.set_dampen(dampen);
        filters.set_buzz(true);

        let disk = exported(&project);

        let name = format!("song_noise_dampen{dampen}");
        assert_eq!(disk.written_in("instruments"), [format!("{name}.lua")]);
        assert_eq!(disk.written_in("sfx"), ["song_noise.wav"]);
        let (undampened, _) = noise_files(&plain);
        let instrument = disk.instrument(&in_game(&format!("instruments/{name}.lua")));
        assert_eq!(instrument.only_sample(), undampened.only_sample());
        assert_eq!(instrument.level(), undampened.level());
        let filter = instrument.only_part().filter.as_ref().unwrap();
        assert_eq!((filter.kind.as_str(), filter.cutoff), ("LOWPASS", cutoff));
        for row in 0..transposes.len() {
            let volumes = |disk: &Disk| -> Vec<f64> {
                sounding(disk, row).iter().map(|step| step.volume).collect()
            };
            assert_eq!(volumes(&disk), volumes(&plain));
        }
    }
}
