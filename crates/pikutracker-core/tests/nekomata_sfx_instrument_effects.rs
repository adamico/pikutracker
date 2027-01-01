mod nekomata_support;
mod picotron_support;
mod support;

use nekomata_support::song::{NekomataSong, TIE, TimedStep};
use nekomata_support::{Disk, GAME, in_game, log_items, nekomata_export_into, opened};
use picotron_support::{note, project_playing};
use pikutracker_core::app::{Action, App};
use pikutracker_core::project::{
    ChainEntry, ChainId, CustomInstrument, InstrumentSound, PhraseId, Project, SfxInstrument, Step,
};
use pikutracker_core::synth::SAMPLES_PER_TICK;

const SONG: &str = "songs/song.lua";
const SAMPLE: &str = "sfx/song_inst9_sfx.wav";
const BASS: u8 = 9;
const SAW: u8 = 2;
const SLIDE: u8 = 1;
const VIBRATO: u8 = 2;
const FADE_IN: u8 = 4;
const ARP_FAST: u8 = 6;
const ARP_SLOW: u8 = 7;
const SLICES: usize = 88;
const SLICE_OF_PITCH_0: usize = 24;
const NEKOMATA_TICKS_PER_STEP: f64 = 6.0;
const LARGEST_CUE: f64 = 255.0;
const LARGEST_TIMING_ERROR_IN_TICKS: f64 = 0.25 + 1e-6;
const LAST_HOP_TARGET: u8 = 0xFE;

fn bass(pitch: u8, effect: u8) -> Step {
    Step::new(pitch, BASS, 5, effect).unwrap()
}

fn playing(speed: i32, steps: &[Step]) -> Project {
    let mut project = project_playing(&[(0, steps)], &[[Some(0), None, None, None]]);
    let phrase = project.phrase_mut(PhraseId::new(0));
    phrase.set_length(steps.len() as i32);
    phrase.set_speed(speed);
    let sound = InstrumentSound::Sfx(SfxInstrument {
        steps: vec![note(36, SAW, 7), note(24, SAW, 6), note(28, SAW, 5)],
        speed: 3,
        loop_start: 1,
        loop_end: 3,
        ..SfxInstrument::default()
    });
    project.set_custom_instrument(BASS, Some(CustomInstrument { name: None, sound }));
    project
}

fn looping(mut project: Project, start: i32, end: i32) -> Project {
    project.phrase_mut(PhraseId::new(0)).set_loop(start, end);
    project
}

fn beside_a_row_of(mut project: Project, speed: i32, steps: i32) -> Project {
    let ruler = PhraseId::new(1);
    let phrase = project.phrase_mut(ruler);
    phrase.set_speed(speed);
    phrase.set_length(steps);
    *project.chain_mut(ChainId::new(1)).entry_mut(0) = Some(ChainEntry::new(ruler));
    project.set_song_cell(0, 1, Some(ChainId::new(1)));
    project
}

fn exported_in_app(project: &Project) -> (App, Disk) {
    let mut disk = Disk::nekomata_project();
    let mut app = opened(project, "song.ptrk", &mut disk);
    nekomata_export_into(&mut app, &mut disk, GAME);
    (app, disk)
}

fn exported_without_a_loss(project: &Project) -> Disk {
    let (mut app, disk) = exported_in_app(project);
    assert_eq!(log_items(&mut app), Vec::<String>::new());
    disk
}

fn song(disk: &Disk) -> NekomataSong {
    disk.song(&in_game(SONG))
}

fn slice_ticks(disk: &Disk) -> f64 {
    let samples = disk.sample(&in_game(SAMPLE)).samples.len() / SLICES;
    samples as f64 / f64::from(SAMPLES_PER_TICK)
}

fn argument(step: &TimedStep, command: &str) -> Option<u8> {
    let digits = step
        .commands
        .iter()
        .find_map(|written| written.strip_prefix(command))?;
    Some(u8::from_str_radix(digits, 16).unwrap())
}

#[derive(Debug)]
struct Struck {
    tick: f64,
    note: String,
    instrument_tick: f64,
}

fn struck_notes(disk: &Disk) -> Vec<Struck> {
    let slice_ticks = slice_ticks(disk);
    song(disk)
        .timed_steps(0, 0)
        .iter()
        .filter(|step| step.note != TIE)
        .map(|step| {
            assert_eq!(argument(step, "PSL"), None, "{step:?}");
            assert_eq!(argument(step, "ARP"), None, "{step:?}");
            let delay = f64::from(argument(step, "DEL").unwrap_or(0));
            Struck {
                tick: step.tick + delay * step.ticks / NEKOMATA_TICKS_PER_STEP,
                note: step.note.clone(),
                instrument_tick: f64::from(argument(step, "STA").unwrap_or(0)) / LARGEST_CUE
                    * slice_ticks,
            }
        })
        .collect()
}

fn note_name(pitch: u8) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    format!("{}{}", NAMES[usize::from(pitch % 12)], pitch / 12 + 2)
}

fn assert_struck(disk: &Disk, expected: &[(usize, u8, usize)], what: &str) {
    let struck = struck_notes(disk);
    let largest_cue_error = slice_ticks(disk) / LARGEST_CUE / 2.0 + LARGEST_TIMING_ERROR_IN_TICKS;
    assert_eq!(struck.len(), expected.len(), "{what}: {struck:#?}");
    for (struck, &(tick, pitch, instrument_tick)) in struck.iter().zip(expected) {
        assert_eq!(struck.note, note_name(pitch), "{what}: {struck:?}");
        assert!(
            (struck.tick - tick as f64).abs() <= LARGEST_TIMING_ERROR_IN_TICKS,
            "{what}: {struck:?} at {tick}"
        );
        assert!(
            (struck.instrument_tick - instrument_tick as f64).abs() <= largest_cue_error,
            "{what}: {struck:?} at tick {instrument_tick} of the instrument"
        );
    }
}

fn filled_pitches(disk: &Disk) -> Vec<usize> {
    let samples = disk.sample(&in_game(SAMPLE)).samples;
    samples
        .chunks(samples.len() / SLICES)
        .enumerate()
        .filter(|(_, slice)| slice.iter().any(|&sample| sample != 0.0))
        .map(|(slice, _)| slice - SLICE_OF_PITCH_0)
        .collect()
}

#[test]
fn a_slide_to_another_pitch_is_a_new_note_from_its_start_and_a_loss_that_jumps_to_its_step() {
    let steps = [bass(24, 0), bass(31, SLIDE), bass(31, SLIDE), bass(31, 0)];

    let (mut app, disk) = exported_in_app(&playing(16, &steps));

    assert_struck(&disk, &[(0, 24, 0), (16, 31, 0)], "slide");
    assert_eq!(
        log_items(&mut app),
        ["PHRASE 00 STEP 01 LOSES ITS SLIDE ENTER GO TO NOTE"]
    );
    app.apply(Action::FocusNext);
    app.apply(Action::Confirm);
    app.apply(Action::PianoKey(0));
    assert_ne!(app.project().phrase(PhraseId::new(0)).step(1), steps[1]);
}

#[test]
fn a_slide_on_the_first_step_glides_from_c4_whatever_its_transpose() {
    let on_c4 = playing(16, &[bass(24, SLIDE), bass(24, 0)]);
    let mut above_c4 = on_c4.clone();
    let mut entry = ChainEntry::new(PhraseId::new(0));
    entry.set_transpose(3);
    *above_c4.chain_mut(ChainId::new(0)).entry_mut(0) = Some(entry);

    exported_without_a_loss(&on_c4);
    let (mut app, _) = exported_in_app(&above_c4);

    assert_eq!(
        log_items(&mut app),
        ["PHRASE 00 STEP 00 LOSES ITS SLIDE ENTER GO TO NOTE"]
    );
}

#[test]
fn a_slide_that_starts_a_phrase_loop_is_lost_when_only_its_repeats_glide() {
    let steps = [bass(31, 0), bass(31, SLIDE), bass(24, 0)];
    let project = beside_a_row_of(looping(playing(8, &steps), 1, 3), 8, 9);

    let (mut app, _) = exported_in_app(&project);

    assert_eq!(
        log_items(&mut app),
        ["PHRASE 00 STEP 01 LOSES ITS SLIDE ENTER GO TO NOTE"]
    );
}

#[test]
fn a_slide_in_a_loose_phrase_is_a_loss_too() {
    let mut project = playing(8, &[bass(24, 0)]);
    let loose = project.phrase_mut(PhraseId::new(5));
    picotron_support::fill_steps(loose, &[bass(24, 0), bass(31, SLIDE)]);
    loose.set_length(2);

    let (mut app, _) = exported_in_app(&project);

    assert_eq!(
        log_items(&mut app),
        ["PHRASE 05 STEP 01 LOSES ITS SLIDE ENTER GO TO NOTE"]
    );
}

#[test]
fn an_arpeggio_plays_its_pitches_at_the_instruments_place_on_the_trackers_ticks() {
    let pitches = [24, 29, 33, 40];
    for (effect, speed, ticks_per_pitch) in [
        (ARP_FAST, 7, 2),
        (ARP_FAST, 8, 2),
        (ARP_FAST, 11, 4),
        (ARP_FAST, 16, 4),
        (ARP_SLOW, 16, 8),
        (ARP_FAST, 32, 4),
        (ARP_FAST, 48, 4),
    ] {
        let steps = pitches.map(|pitch| bass(pitch, effect));

        let disk = exported_without_a_loss(&playing(speed, &steps));

        let speed = speed as usize;
        let expected: Vec<(usize, u8, usize)> = (0..4 * speed)
            .filter(|tick| tick.is_multiple_of(speed) || tick.is_multiple_of(ticks_per_pitch))
            .map(|tick| (tick, pitches[tick / ticks_per_pitch % 4], tick % speed))
            .collect();
        assert_struck(&disk, &expected, &format!("effect {effect}, Speed {speed}"));
        assert_eq!(filled_pitches(&disk), (24..=40).collect::<Vec<_>>());
    }
}

#[test]
fn an_arpeggio_over_steps_of_one_pitch_goes_on_inside_the_instrument() {
    let steps = [
        bass(24, ARP_FAST),
        bass(24, ARP_FAST),
        bass(31, 0),
        bass(24, ARP_FAST),
    ];

    let disk = exported_without_a_loss(&playing(12, &steps));

    assert_struck(
        &disk,
        &[
            (0, 24, 0),
            (8, 31, 8),
            (12, 24, 12),
            (24, 31, 0),
            (36, 24, 0),
            (40, 31, 4),
            (44, 24, 8),
        ],
        "arpeggio",
    );
}

#[test]
fn a_note_held_into_a_phrase_loop_goes_on_in_the_first_pass_and_starts_again_on_each_repeat() {
    let steps = [bass(24, 0); 6];
    let project = beside_a_row_of(looping(playing(8, &steps), 2, 6), 8, 16);

    let disk = exported_without_a_loss(&project);

    assert_struck(
        &disk,
        &[(0, 24, 0), (48, 24, 0), (80, 24, 0), (112, 24, 0)],
        "loop",
    );
    let row = song(&disk).row_ticks(0);
    assert!((row - 128.0).abs() < 1e-6, "{row}");
}

#[test]
fn a_loop_whose_notes_start_inside_the_instrument_has_its_own_places_on_each_repeat() {
    let steps = [
        bass(24, 0),
        bass(24, VIBRATO),
        bass(24, 0),
        bass(24, 0),
        note(12, SAW, 5),
    ];
    let project = beside_a_row_of(looping(playing(8, &steps), 1, 5), 8, 13);

    let disk = exported_without_a_loss(&project);

    assert_struck(
        &disk,
        &[
            (0, 24, 0),
            (16, 24, 16),
            (32, 12, 0),
            (40, 24, 0),
            (48, 24, 8),
            (64, 12, 0),
            (72, 24, 0),
            (80, 24, 8),
            (96, 12, 0),
        ],
        "loop",
    );
    let song = song(&disk);
    let phrase = song.phrase_at(0, 0).unwrap();
    assert_eq!(phrase.steps[5].instrument.as_deref(), Some("inst9"));
    assert_eq!(phrase.steps.len(), 7);
}

#[test]
fn an_arpeggio_held_into_a_phrase_loop_has_its_own_places_on_each_repeat() {
    let steps = [24, 24, 33, 36].map(|pitch| bass(pitch, ARP_FAST));
    let project = beside_a_row_of(looping(playing(16, &steps), 1, 2), 16, 4);

    let disk = exported_without_a_loss(&project);

    let pass = |tick: usize, at: usize| {
        [
            (tick, 24, at),
            (tick + 8, 33, at + 8),
            (tick + 12, 36, at + 12),
        ]
    };
    assert_struck(
        &disk,
        &[pass(0, 0), pass(16, 16), pass(32, 0), pass(48, 0)].concat(),
        "loop",
    );
}

#[test]
fn a_cut_phrase_holds_its_note_into_the_loop_it_never_repeats() {
    let project = beside_a_row_of(looping(playing(8, &[bass(24, 0); 8]), 2, 8), 8, 5);

    let disk = exported_without_a_loss(&project);

    let song = song(&disk);
    let steps = &song.phrase_at(0, 0).unwrap().steps;
    assert_eq!(
        steps
            .iter()
            .map(|step| step.note.as_str())
            .collect::<Vec<_>>(),
        ["C4", TIE, TIE, TIE, TIE]
    );
}

#[test]
fn a_full_length_loop_with_a_fade_stays_in_reach_of_hop() {
    let mut steps = vec![bass(24, 0); 31];
    steps.push(bass(24, FADE_IN));
    let project = beside_a_row_of(looping(playing(16, &steps), 16, 32), 32, 32);

    let disk = exported_without_a_loss(&project);

    assert_struck(
        &disk,
        &[
            (0, 24, 0),
            (496, 24, 0),
            (512, 24, 0),
            (752, 24, 0),
            (768, 24, 0),
            (1008, 24, 0),
        ],
        "loop",
    );
    for step in song(&disk).timed_steps(0, 0) {
        assert!(argument(&step, "HOP").is_none_or(|to| to <= LAST_HOP_TARGET));
    }
}

#[test]
fn a_slide_written_as_a_note_does_not_cost_a_slow_arpeggio_its_split() {
    let mut steps: Vec<Step> = [24, 29, 33, 40]
        .map(|pitch| Step::new(pitch, SAW, 5, ARP_FAST).unwrap())
        .to_vec();
    steps.push(bass(12, SLIDE));

    let (mut app, _) = exported_in_app(&playing(255, &steps));

    assert_eq!(
        log_items(&mut app),
        ["PHRASE 00 STEP 04 LOSES ITS SLIDE ENTER GO TO NOTE"]
    );
}

#[test]
fn an_arpeggio_out_of_reach_plays_its_own_pitches_and_is_a_loss() {
    let steps = [24, 29, 33, 40]
        .map(|pitch| bass(pitch, ARP_FAST))
        .repeat(5);

    let (mut app, disk) = exported_in_app(&looping(playing(64, &steps), 16, 20));

    assert_eq!(
        log_items(&mut app),
        ["PHRASE 00 STEP 00 LOSES ITS ARPEGGIO ENTER GO TO NOTE"]
    );
    let heard: Vec<String> = struck_notes(&disk)
        .into_iter()
        .map(|struck| struck.note)
        .collect();
    assert_eq!(heard, ["C4", "F4", "A4", "E5"].repeat(5));
}

#[test]
fn an_arpeggio_beside_a_note_too_long_for_its_cues_is_a_loss_at_each_of_its_steps() {
    let arpeggio = [24, 24, 31, 31].map(|pitch| bass(pitch, ARP_FAST));
    let beside_a_note_of = |speed: i32| {
        let mut project = playing(16, &arpeggio);
        let held = project.phrase_mut(PhraseId::new(5));
        picotron_support::fill_steps(held, &[bass(24, 0); 32]);
        held.set_length(32);
        held.set_speed(speed);
        project
    };

    exported_without_a_loss(&beside_a_note_of(15));
    let (mut app, _) = exported_in_app(&beside_a_note_of(255));

    assert_eq!(
        log_items(&mut app),
        [
            "PHRASE 00 STEP 00 PLAYS ITS INSTRUMENT OUT OF TIME ENTER GO TO NOTE",
            "PHRASE 00 STEP 01 PLAYS ITS INSTRUMENT OUT OF TIME ENTER GO TO NOTE",
            "PHRASE 00 STEP 02 PLAYS ITS INSTRUMENT OUT OF TIME ENTER GO TO NOTE",
            "PHRASE 00 STEP 03 PLAYS ITS INSTRUMENT OUT OF TIME ENTER GO TO NOTE",
        ]
    );
}

#[test]
fn an_arpeggio_that_outlasts_its_instrument_is_no_loss() {
    let mut project = playing(32, &[24, 29, 33, 40].map(|pitch| bass(pitch, ARP_FAST)));
    let sound = InstrumentSound::Sfx(SfxInstrument {
        steps: vec![note(36, SAW, 7), note(24, SAW, 6)],
        speed: 3,
        ..SfxInstrument::default()
    });
    project.set_custom_instrument(BASS, Some(CustomInstrument { name: None, sound }));

    exported_without_a_loss(&project);
}
