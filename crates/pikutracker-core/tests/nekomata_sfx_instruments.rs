mod nekomata_support;
mod picotron_support;
mod support;

use nekomata_support::song::{NekomataStep, TIE};
use nekomata_support::{Disk, GAME, exported, in_game, log_items, nekomata_export_into, opened};
use picotron_support::{fill_steps, note, project_playing};
use pikutracker_core::app::Action;
use pikutracker_core::player::PlayTarget;
use pikutracker_core::project::{
    ChainEntry, ChainId, CustomInstrument, InstrumentSound, PhraseId, Project, SfxInstrument, Step,
};
use pikutracker_core::synth::{SAMPLE_RATE, SAMPLES_PER_TICK};
use support::wav::Recording;
use support::{pane_text, render_play, status_line};

const SONG: &str = "songs/song.lua";
const SAMPLE: &str = "sfx/song_inst9_bass.wav";
const INSTRUMENT: &str = "instruments/song_inst9_bass.lua";
const BASS: u8 = 9;
const SAW: u8 = 2;
const PULSE: u8 = 4;
const LOUDEST: u8 = 7;
const SLICES: usize = 88;
const SLICE_OF_PITCH_0: i32 = 24;
const SPEED: u8 = 16;
const SLIDE: u8 = 1;
const VIBRATO: u8 = 2;
const DROP: u8 = 3;
const FADE_IN: u8 = 4;
const SAMPLES_THE_TRACKER_STARTS_A_REPEAT_EARLY: usize = 1;
const CROSSFADE_SAMPLES: usize = 64;
const LARGEST_ERROR: f32 = 1.0 / 32_768.0;

fn plucked() -> SfxInstrument {
    SfxInstrument {
        steps: vec![
            note(36, PULSE, 7),
            note(24, SAW, 6),
            Step::new(28, SAW, 5, FADE_IN).unwrap(),
            note(31, SAW, 4),
        ],
        speed: 3,
        ..SfxInstrument::default()
    }
}

fn looping() -> SfxInstrument {
    SfxInstrument {
        loop_start: 1,
        loop_end: 3,
        ..plucked()
    }
}

fn with_bass(mut project: Project, sfx: SfxInstrument) -> Project {
    project.set_custom_instrument(
        BASS,
        Some(CustomInstrument {
            name: Some("BASS".to_owned()),
            sound: InstrumentSound::Sfx(sfx),
        }),
    );
    project
}

fn playing(steps: &[Step], sfx: SfxInstrument) -> Project {
    let mut project = project_playing(&[(0, steps)], &[[Some(0), None, None, None]]);
    let phrase = project.phrase_mut(PhraseId::new(0));
    phrase.set_length(steps.len() as i32);
    phrase.set_speed(SPEED.into());
    with_bass(project, sfx)
}

fn transposed(mut project: Project, semitones: i32) -> Project {
    let mut entry = ChainEntry::new(PhraseId::new(0));
    entry.set_transpose(semitones);
    *project.chain_mut(ChainId::new(0)).entry_mut(1) = Some(entry);
    project
}

fn samples_of(ticks: usize) -> usize {
    ticks * SAMPLES_PER_TICK as usize
}

fn steps_long(steps: usize) -> usize {
    samples_of(steps * usize::from(SPEED))
}

fn in_the_tracker(sfx: SfxInstrument, pitch: u8, transpose: i8, steps: usize) -> Vec<f32> {
    let held = vec![note(pitch, BASS, LOUDEST); steps];
    render_play(
        playing(&held, sfx),
        PlayTarget::Phrase {
            phrase: PhraseId::new(0),
            transpose,
            from_step: 0,
        },
        steps_long(steps) - SAMPLES_THE_TRACKER_STARTS_A_REPEAT_EARLY,
    )
}

fn slice(recording: &Recording, pitch: i32) -> &[f32] {
    let frames = recording.samples.len() / SLICES;
    let from = (pitch + SLICE_OF_PITCH_0) as usize * frames;
    &recording.samples[from..from + frames]
}

fn is_silent(samples: &[f32]) -> bool {
    samples.iter().all(|&sample| sample == 0.0)
}

fn filled_pitches(recording: &Recording) -> Vec<i32> {
    (0..SLICES as i32)
        .map(|slice| slice - SLICE_OF_PITCH_0)
        .filter(|&pitch| !is_silent(slice(recording, pitch)))
        .collect()
}

fn slice_length(disk: &Disk) -> usize {
    let recording = disk.sample(&in_game(SAMPLE));
    assert!(recording.samples.len().is_multiple_of(SLICES));
    recording.samples.len() / SLICES
}

fn assert_plays(slice: &[f32], tracker: &[f32]) {
    assert!(
        slice.len() >= tracker.len(),
        "{} < {}",
        slice.len(),
        tracker.len()
    );
    for (index, (heard, expected)) in slice.iter().zip(tracker).enumerate() {
        assert!(
            (heard - expected).abs() <= LARGEST_ERROR,
            "sample {index}: {heard} against {expected}"
        );
    }
}

fn nekomata_steps(disk: &Disk) -> Vec<NekomataStep> {
    disk.song(&in_game(SONG))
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

fn exported_in_app(project: &Project) -> (pikutracker_core::app::App, Disk) {
    let mut disk = Disk::nekomata_project();
    let mut app = opened(project, "song.ptrk", &mut disk);
    nekomata_export_into(&mut app, &mut disk, GAME);
    (app, disk)
}

#[test]
fn each_filled_slice_holds_what_the_tracker_plays_for_its_pitch() {
    let disk = exported(&playing(&[note(30, BASS, 7), note(33, BASS, 5)], looping()));

    let recording = disk.sample(&in_game(SAMPLE));

    assert_eq!(recording.rate, SAMPLE_RATE);
    for pitch in 30..=33 {
        assert_plays(
            slice(&recording, pitch.into()),
            &in_the_tracker(looping(), pitch, 0, 1),
        );
    }
}

#[test]
fn the_instrument_plays_the_slice_of_its_note_once() {
    let disk = exported(&playing(&[note(30, BASS, 7)], looping()));

    let instrument = disk.instrument(&in_game(INSTRUMENT));

    let sample = instrument.only_sample();
    assert_eq!(sample.name, "song_inst9_bass");
    assert_eq!(sample.slices, Some(88));
    assert_eq!(sample.play_mode, "FORWARD");
    assert_eq!(
        (sample.start, sample.loop_start, sample.length),
        (0.0, 0.0, 1.0)
    );
    assert!((instrument.level() - 1.0).abs() < f64::EPSILON);
    assert_eq!(disk.written_in("sfx"), ["song_inst9_bass.wav"]);
}

#[test]
fn slices_are_filled_from_the_lowest_to_the_highest_pitch_played_with_transposes() {
    let steps = [note(12, BASS, 7), note(20, BASS, 5), note(50, SAW, 5)];

    let untransposed = exported(&playing(&steps, plucked()));
    let with_a_transpose = exported(&transposed(playing(&steps, plucked()), -15));

    let filled = |disk: &Disk| filled_pitches(&disk.sample(&in_game(SAMPLE)));
    assert_eq!(filled(&untransposed), (12..=20).collect::<Vec<_>>());
    assert_eq!(filled(&with_a_transpose), (-3..=20).collect::<Vec<_>>());
    assert_plays(
        slice(&with_a_transpose.sample(&in_game(SAMPLE)), -3),
        &in_the_tracker(plucked(), 12, -15, 1)[..samples_of(12)],
    );
}

#[test]
fn the_pitches_an_arpeggio_reads_are_filled() {
    let fast_arpeggio = |pitch| Step::new(pitch, BASS, 5, 6).unwrap();
    let steps = [
        fast_arpeggio(24),
        note(40, SAW, 5),
        note(20, SAW, 0),
        note(24, SAW, 5),
    ];

    let disk = exported(&playing(&steps, looping()));

    assert_eq!(
        filled_pitches(&disk.sample(&in_game(SAMPLE))),
        (20..=40).collect::<Vec<_>>()
    );
}

#[test]
fn a_slice_lasts_as_long_as_the_longest_note_with_the_instruments_loop_written_out() {
    let held = [
        note(30, BASS, 7),
        note(30, BASS, 7),
        note(30, BASS, 3),
        note(40, BASS, 7),
    ];

    let disk = exported(&playing(&held, looping()));

    assert_eq!(slice_length(&disk), steps_long(3) + CROSSFADE_SAMPLES);
    assert_plays(
        slice(&disk.sample(&in_game(SAMPLE)), 30),
        &in_the_tracker(looping(), 30, 0, 3),
    );
}

#[test]
fn the_longest_note_is_looked_for_in_loose_phrases_too() {
    let mut project = playing(&[note(30, BASS, 7)], looping());
    let loose = project.phrase_mut(PhraseId::new(5));
    fill_steps(loose, &[note(44, BASS, 7); 2]);
    loose.set_length(2);
    loose.set_speed(40);

    let disk = exported(&project);

    assert_eq!(slice_length(&disk), samples_of(80) + CROSSFADE_SAMPLES);
    assert_eq!(
        filled_pitches(&disk.sample(&in_game(SAMPLE))),
        (30..=44).collect::<Vec<_>>()
    );
}

#[test]
fn a_note_cut_by_the_end_of_its_row_counts_up_to_the_cut() {
    let mut project = playing(&[note(30, BASS, 7); 8], looping());
    project.phrase_mut(PhraseId::new(0)).set_loop(0, 8);
    let phrase = project.phrase_mut(PhraseId::new(1));
    fill_steps(phrase, &[note(20, SAW, 5); 3]);
    phrase.set_length(3);
    phrase.set_speed(SPEED.into());
    *project.chain_mut(ChainId::new(1)).entry_mut(0) = Some(ChainEntry::new(PhraseId::new(1)));
    project.set_song_cell(0, 1, Some(ChainId::new(1)));

    assert_eq!(
        slice_length(&exported(&project)),
        steps_long(3) + CROSSFADE_SAMPLES
    );
}

#[test]
fn a_slice_stops_where_an_instrument_without_a_loop_has_ended() {
    let disk = exported(&playing(&[note(30, BASS, 7)], plucked()));

    let instrument_ticks = 4 * 3;
    assert_eq!(
        slice_length(&disk),
        samples_of(instrument_ticks) + CROSSFADE_SAMPLES
    );
    let after_the_end = samples_of(instrument_ticks) + CROSSFADE_SAMPLES;
    assert!(is_silent(
        &in_the_tracker(plucked(), 30, 0, 1)[after_the_end..]
    ));
}

#[test]
fn an_instrument_that_has_ended_plays_again_at_the_next_step_as_in_the_tracker() {
    let held = [note(30, BASS, 7); 3];

    let disk = exported(&playing(&held, plucked()));

    assert_eq!(tokens(&disk), ["F#4"; 3]);
    let tracker = in_the_tracker(plucked(), 30, 0, 3);
    for step in 0..3 {
        let from = steps_long(step) + CROSSFADE_SAMPLES;
        assert!(!is_silent(&tracker[from..from + samples_of(4)]));
    }
}

#[test]
fn an_instrument_as_long_as_a_step_stays_silent_for_one_step_before_it_plays_again() {
    let one_step = SfxInstrument {
        steps: vec![note(24, SAW, 7); 2],
        speed: SPEED / 2,
        ..SfxInstrument::default()
    };

    let disk = exported(&playing(&[note(30, BASS, 7); 4], one_step.clone()));

    let tracker = in_the_tracker(one_step, 30, 0, 4);
    let sounds: Vec<bool> = (0..4)
        .map(|step| {
            let from = steps_long(step) + 2 * CROSSFADE_SAMPLES;
            !is_silent(&tracker[from..steps_long(step + 1) - 1])
        })
        .collect();
    assert_eq!(sounds, [true, false, true, true]);
    assert_eq!(tokens(&disk), ["F#4", TIE, "F#4", "F#4"]);
}

#[test]
fn a_looping_instrument_is_held_over_steps() {
    let held = [note(30, BASS, 7), note(30, BASS, 7), note(30, BASS, 3)];

    assert_eq!(
        tokens(&exported(&playing(&held, looping()))),
        ["F#4", TIE, TIE]
    );
}

#[test]
fn a_fade_in_and_a_drop_start_the_instrument_again_as_in_the_tracker() {
    let drop = Step::new(30, BASS, 5, DROP).unwrap();

    let disk = exported(&playing(&[note(30, BASS, 5), drop], looping()));

    assert_eq!(tokens(&disk), ["F#4", "F#4"]);

    let fade = Step::new(30, BASS, 5, FADE_IN).unwrap();
    let faded = exported(&playing(&[note(30, BASS, 5), fade], looping()));

    let notes: Vec<String> = tokens(&faded)
        .into_iter()
        .filter(|token| token != TIE)
        .collect();
    assert_eq!(notes, ["F#4", "F#4"]);
}

#[test]
fn a_phrase_loop_starts_the_instrument_again_on_each_repeat() {
    let mut project = playing(&[note(30, BASS, 5); 6], looping());
    project.phrase_mut(PhraseId::new(0)).set_loop(2, 6);

    let disk = exported(&project);

    let (first_pass, repeated) = (["F#4", TIE, TIE, TIE, TIE, TIE], ["F#4"]);
    assert_eq!(tokens(&disk), [&first_pass[..], &repeated[..]].concat());
    assert_eq!(slice_length(&disk), steps_long(6) + CROSSFADE_SAMPLES);
}

#[test]
fn vibrato_bends_the_slice_and_the_note_after_it_goes_on_inside_the_slice() {
    let vibrato = Step::new(30, BASS, 5, VIBRATO).unwrap();
    let steps = [note(30, BASS, 5), vibrato, note(30, BASS, 5)];

    let written = nekomata_steps(&exported(&playing(&steps, looping())));

    assert_eq!(
        written
            .iter()
            .map(|step| step.note.as_str())
            .collect::<Vec<_>>(),
        ["F#4", TIE, "F#4"]
    );
    assert!(
        written[1]
            .commands
            .iter()
            .any(|command| command.starts_with("PVB"))
    );
    let [None, None, Some(cued)] = cues(&written)[..] else {
        panic!("{written:?}");
    };
    assert!((cued - 2.0 / 3.0).abs() < 0.01, "{cued}");
}

fn cues(steps: &[NekomataStep]) -> Vec<Option<f64>> {
    steps
        .iter()
        .map(|step| {
            let cue = step
                .commands
                .iter()
                .find_map(|command| command.strip_prefix("STA"))?;
            Some(f64::from(u8::from_str_radix(cue, 16).unwrap()) / 255.0)
        })
        .collect()
}

#[test]
fn a_drop_to_another_pitch_goes_on_inside_the_slice_as_in_the_tracker() {
    let drop = Step::new(33, BASS, 5, DROP).unwrap();

    let disk = exported(&playing(&[note(30, BASS, 5), drop], looping()));

    assert_eq!(tokens(&disk), ["F#4", "A4"]);
    let [None, Some(cued)] = cues(&nekomata_steps(&disk))[..] else {
        panic!("{:?}", nekomata_steps(&disk));
    };
    assert!((cued - 0.5).abs() < 0.01, "{cued}");
    assert_eq!(slice_length(&disk), steps_long(2) + CROSSFADE_SAMPLES);
}

#[test]
fn a_slide_to_the_same_pitch_holds_the_instrument() {
    let slide = Step::new(30, BASS, 3, SLIDE).unwrap();

    let disk = exported(&playing(&[note(30, BASS, 5), slide], looping()));

    assert_eq!(tokens(&disk), ["F#4", TIE]);
}

#[test]
fn the_instruments_own_buzz_is_in_its_slices_and_its_dampen_on_its_part() {
    let mut buzzed = looping();
    buzzed.filters.set_buzz(true);
    let mut filtered = buzzed.clone();
    filtered.filters.set_dampen(2);

    let (mut app, disk) = exported_in_app(&playing(&[note(30, BASS, 7)], filtered));

    assert_plays(
        slice(&disk.sample(&in_game(SAMPLE)), 30),
        &in_the_tracker(buzzed, 30, 0, 1),
    );
    let instrument = disk.instrument(&in_game(INSTRUMENT));
    assert_eq!(
        instrument.only_part().filter.as_ref().unwrap().kind,
        "LOWPASS"
    );
    assert_eq!(log_items(&mut app), Vec::<String>::new());
}

#[test]
fn the_instruments_own_reverb_is_a_loss_that_jumps_to_the_instrument() {
    let mut echoing = looping();
    echoing.filters.set_reverb(2);

    let (mut app, disk) = exported_in_app(&playing(&[note(30, BASS, 7)], echoing));

    assert_plays(
        slice(&disk.sample(&in_game(SAMPLE)), 30),
        &in_the_tracker(looping(), 30, 0, 1),
    );
    assert_eq!(
        log_items(&mut app),
        ["INSTRUMENT 9 BASS LOSES REVERB ENTER GO TO INSTRUMENT"]
    );
    app.apply(Action::FocusNext);
    app.apply(Action::Confirm);
    assert!(app.grid().text_dump().starts_with("INSTRUMENT 9"));
}

#[test]
fn an_sfx_instrument_is_not_a_loss() {
    let (mut app, _) = exported_in_app(&playing(&[note(30, BASS, 7)], plucked()));

    assert!(
        status_line(&app).contains("EXPORTED TO GAME"),
        "{}",
        status_line(&app)
    );
    assert_eq!(log_items(&mut app), Vec::<String>::new());
}

#[test]
fn a_custom_instrument_the_project_does_not_define_is_silent_as_in_the_tracker() {
    let mut project = project_playing(&[(0, &[note(30, BASS, 7)])], &[[Some(0), None, None, None]]);
    project.phrase_mut(PhraseId::new(0)).set_length(1);

    let (mut app, disk) = exported_in_app(&project);

    assert!(is_silent(
        &disk.sample(&in_game("sfx/song_inst9.wav")).samples
    ));
    assert_eq!(log_items(&mut app), Vec::<String>::new());
}

#[test]
fn notes_transposed_past_the_slices_are_losses_that_jump_to_their_step() {
    let steps = [
        note(5, SAW, 5),
        note(30, BASS, 5),
        note(60, BASS, 5),
        note(60, BASS, 5),
    ];
    let project = transposed(playing(&steps, looping()), 4);

    let (mut app, disk) = exported_in_app(&project);

    assert_eq!(
        filled_pitches(&disk.sample(&in_game(SAMPLE))),
        (30..=60).collect::<Vec<_>>()
    );
    assert_eq!(
        log_items(&mut app),
        ["PHRASE 00 STEP 02 IS SILENT, TRANSPOSED TOO FAR ENTER GO TO NOTE"]
    );
    app.apply(Action::FocusNext);
    app.apply(Action::Confirm);
    app.apply(Action::PianoKey(0));
    let phrase = app.project().phrase(PhraseId::new(0));
    assert_ne!(phrase.step(2), steps[2]);
    assert!(pane_text(&app, pikutracker_core::app::layout::PHRASE, 0).starts_with("PHRASE 00"));
}

#[test]
fn notes_transposed_below_the_first_slice_are_losses_too() {
    let project = transposed(
        playing(&[note(5, BASS, 5), note(30, BASS, 5)], looping()),
        -30,
    );

    let (mut app, _) = exported_in_app(&project);

    assert_eq!(
        log_items(&mut app),
        ["PHRASE 00 STEP 00 IS SILENT, TRANSPOSED TOO FAR ENTER GO TO NOTE"]
    );
}

#[test]
fn an_edited_instrument_file_still_fits_the_sample_of_a_later_export() {
    let edited = "return { sample = \"song_inst9_bass\", play_mode = synth.FORWARD, slices = 88, cutoff = 0.5 }\n";
    let mut disk = Disk::nekomata_project().with(&in_game(INSTRUMENT), edited);
    let longer = [note(20, BASS, 7), note(20, BASS, 7), note(45, BASS, 5)];
    let mut app = opened(&playing(&longer, looping()), "song.ptrk", &mut disk);

    nekomata_export_into(&mut app, &mut disk, GAME);

    assert_eq!(disk.file(&in_game(INSTRUMENT)), Some(edited));
    let recording = disk.sample(&in_game(SAMPLE));
    for pitch in [20, 45] {
        assert_plays(
            slice(&recording, i32::from(pitch)),
            &in_the_tracker(looping(), pitch, 0, 2),
        );
    }
    let shorter = exported(&playing(&[note(30, BASS, 7)], looping()));
    assert_eq!(
        shorter.instrument(&in_game(INSTRUMENT)),
        exported(&playing(&longer, looping())).instrument(&in_game(INSTRUMENT))
    );
}
