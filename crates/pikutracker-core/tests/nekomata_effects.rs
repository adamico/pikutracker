mod nekomata_support;
mod picotron_support;
mod support;

use nekomata_support::song::{NekomataStep, TIE};
use nekomata_support::{Disk, GAME, exported, in_game, log_items, nekomata_export_into, opened};
use picotron_support::{note, project_playing};
use pikutracker_core::app::{Action, App, KeyContext};
use pikutracker_core::project::{PhraseId, Project, Step};
use support::status_line;

const SONG: &str = "songs/song.lua";
const SLIDE: u8 = 1;
const VIBRATO: u8 = 2;
const DROP: u8 = 3;
const FADE_IN: u8 = 4;
const FADE_OUT: u8 = 5;
const ARP_FAST: u8 = 6;
const ARP_SLOW: u8 = 7;
const CUSTOM_INSTRUMENT: u8 = 8;

fn one_phrase_project(steps: &[Step]) -> Project {
    project_playing(&[(0, steps)], &[[Some(0), None, None, None]])
}

fn at_speed(speed: i32, steps: &[Step]) -> Project {
    let mut project = one_phrase_project(steps);
    project.phrase_mut(PhraseId::new(0)).set_speed(speed);
    project
}

fn with_effect(pitch: u8, volume: u8, effect: u8) -> Step {
    Step::new(pitch, 2, volume, effect).unwrap()
}

fn arpeggio(effect: u8, pitches: [u8; 4]) -> [Step; 4] {
    pitches.map(|pitch| with_effect(pitch, 5, effect))
}

fn written_steps(project: &Project) -> Vec<NekomataStep> {
    let song = exported(project).song(&in_game(SONG));
    song.phrase_at(0, 0).unwrap().steps.clone()
}

fn written(project: &Project) -> Vec<(String, Vec<String>)> {
    written_steps(project)
        .into_iter()
        .map(|step| (step.note, step.commands))
        .collect()
}

fn step(note: &str, commands: &[&str]) -> (String, Vec<String>) {
    (
        note.to_owned(),
        commands.iter().map(|&command| command.to_owned()).collect(),
    )
}

fn exported_in_app(project: &Project) -> App {
    let mut disk = Disk::nekomata_project();
    let mut app = opened(project, "song.ptrk", &mut disk);
    nekomata_export_into(&mut app, &mut disk, GAME);
    app
}

#[test]
fn a_slide_glides_into_its_note_over_the_whole_step() {
    let steps = written_steps(&one_phrase_project(&[
        note(12, 2, 5),
        with_effect(19, 5, SLIDE),
    ]));

    assert_eq!(steps[1].note, "G3");
    assert_eq!(steps[1].commands, ["PSL06"]);
}

#[test]
fn a_slide_onto_the_held_note_is_a_tie_with_no_glide() {
    let steps = written_steps(&one_phrase_project(&[
        note(12, 2, 5),
        with_effect(12, 3, SLIDE),
    ]));

    assert_eq!(steps[1].note, TIE);
    assert!(steps[1].commands.is_empty(), "{:?}", steps[1]);
}

#[test]
fn vibrato_swings_a_quarter_semitone_once_every_16_ticks_of_its_speed() {
    let vibrato = [note(12, 2, 5), with_effect(14, 5, VIBRATO)];

    assert_eq!(written(&at_speed(16, &vibrato))[1], step("D3", &["PVBB2"]));
    assert_eq!(written(&at_speed(8, &vibrato))[1], step("D3", &["PVB52"]));
}

#[test]
fn vibrato_on_a_held_note_is_a_tie_that_swings() {
    let steps = written(&one_phrase_project(&[
        note(12, 2, 5),
        with_effect(12, 5, VIBRATO),
        with_effect(12, 5, VIBRATO),
    ]));

    assert_eq!(steps[1], step(TIE, &["PVBB2"]));
    assert_eq!(steps[2], step(TIE, &["PVBB2"]));
}

#[test]
fn the_step_after_vibrato_or_drop_strikes_its_note_again_to_stop_it() {
    for effect in [VIBRATO, DROP] {
        let steps = written(&one_phrase_project(&[
            with_effect(12, 5, effect),
            note(12, 2, 5),
        ]));

        assert_eq!(steps[1], step("C3", &[]), "after effect {effect}");
    }
}

#[test]
fn drop_bends_down_an_octave_by_the_middle_of_its_step() {
    let steps = written(&one_phrase_project(&[
        with_effect(24, 5, DROP),
        note(12, 2, 5),
        with_effect(12, 5, DROP),
    ]));

    assert_eq!(steps[0], step("C4", &["PBNC0"]));
    assert_eq!(steps[2], step(TIE, &["PBNC0"]));
}

#[test]
fn drop_on_a_custom_instrument_writes_no_bend_since_pico_8_plays_none() {
    let steps = written(&one_phrase_project(&[Step::new(
        24,
        CUSTOM_INSTRUMENT,
        5,
        DROP,
    )
    .unwrap()]));

    assert_eq!(steps[0], step("C4", &[]));
}

#[test]
fn a_fade_is_written_at_the_volume_it_reaches_halfway_through_its_step() {
    let song = exported(&one_phrase_project(&[
        with_effect(12, 6, FADE_IN),
        note(12, 2, 6),
        with_effect(12, 6, FADE_OUT),
    ]))
    .song(&in_game(SONG));

    let played = song.played_steps(0, 0);
    let volumes: Vec<f64> = played.iter().take(3).map(|step| step.volume).collect();
    assert_eq!(volumes, [3.0 / 7.0, 6.0 / 7.0, 3.0 / 7.0]);
    let notes: Vec<&str> = played
        .iter()
        .take(3)
        .map(|step| step.note.as_str())
        .collect();
    assert_eq!(notes, ["C3", TIE, TIE]);
}

#[test]
fn a_fast_arpeggio_is_one_arp_of_its_groups_intervals_held_through_its_group() {
    let steps = written(&one_phrase_project(&arpeggio(ARP_FAST, [12, 16, 19, 16])));

    assert_eq!(
        steps[..4],
        [
            step("C3", &["ARP47", "ARC22"]),
            step(TIE, &[]),
            step(TIE, &[]),
            step(TIE, &[]),
        ]
    );
}

#[test]
fn a_slow_arpeggio_walks_at_half_the_fast_rate() {
    let steps = written(&at_speed(8, &arpeggio(ARP_SLOW, [12, 16, 19, 16])));

    assert_eq!(steps[0], step("C3", &["ARP47", "ARC23"]));
}

#[test]
fn an_arpeggio_of_two_pitches_is_an_arp_with_one_interval() {
    let steps = written(&one_phrase_project(&arpeggio(ARP_FAST, [12, 19, 12, 19])));

    assert_eq!(steps[0], step("C3", &["ARP70", "ARC22"]));
}

#[test]
fn an_arpeggio_starts_on_the_pitch_pico_8_plays_at_the_start_of_its_step() {
    let mut steps = arpeggio(ARP_FAST, [16, 12, 16, 19]);
    steps[0] = with_effect(16, 0, 0);

    let written = written(&at_speed(2, &steps));

    assert_eq!(written[1], step("C3", &["ARP47", "ARC26"]));
    assert_eq!(written[2], step(TIE, &[]));
}

#[test]
fn the_step_after_an_arpeggio_strikes_its_note_again() {
    let mut steps = arpeggio(ARP_FAST, [12, 16, 19, 16]).to_vec();
    steps.push(note(16, 2, 5));

    assert_eq!(written(&one_phrase_project(&steps))[4], step("E3", &[]));
}

#[test]
fn an_arpeggio_that_does_not_fit_one_arp_plays_its_notes_and_is_one_loss() {
    let project = one_phrase_project(&arpeggio(ARP_FAST, [12, 16, 19, 24]));

    let steps = written(&project);
    let mut app = exported_in_app(&project);

    assert_eq!(steps[0], step("C3", &[]));
    assert_eq!(steps[3], step("C4", &[]));
    assert!(
        status_line(&app).starts_with("! EXPORTED TO GAME: 1 LOSS."),
        "{}",
        status_line(&app)
    );
    assert_eq!(
        log_items(&mut app),
        ["PHRASE 00 STEP 00 LOSES ITS ARPEGGIO ENTER GO TO NOTE"]
    );
}

#[test]
fn selecting_an_arpeggio_loss_jumps_to_its_step() {
    let mut steps = vec![note(12, 2, 5); 4];
    steps.extend(arpeggio(ARP_FAST, [12, 24, 16, 19]));
    let project = one_phrase_project(&steps);
    let mut app = exported_in_app(&project);
    log_items(&mut app);
    app.apply(Action::FocusNext);

    app.apply(Action::Confirm);
    app.apply(Action::PianoKey(0));

    assert_eq!(app.key_context(), KeyContext::PhrasePitch);
    let phrase = app.project().phrase(PhraseId::new(0));
    let changed: Vec<usize> = (0..8)
        .filter(|&index| phrase.step(index) != steps[index])
        .collect();
    assert_eq!(changed, [4]);
}

#[test]
fn an_arpeggio_on_the_last_step_keeps_its_commands_beside_the_phrase_ending() {
    let mut project = one_phrase_project(&arpeggio(ARP_FAST, [12, 16, 19, 16]));
    project.phrase_mut(PhraseId::new(0)).set_length(1);

    let steps = written_steps(&project);

    assert_eq!(steps[0].commands, ["ARP47", "ARC22", "HOPFF"]);
}

fn looping_arpeggio(loop_start: i32) -> Project {
    let mut steps = arpeggio(ARP_FAST, [12, 16, 19, 16]).to_vec();
    steps.extend(arpeggio(ARP_FAST, [12, 16, 19, 16]));
    let mut project = at_speed(2, &steps);
    project.phrase_mut(PhraseId::new(0)).set_loop(loop_start, 8);
    project
}

#[test]
fn an_arpeggio_whose_repeats_start_out_of_phase_is_a_loss_at_the_loop_start() {
    let mut app = exported_in_app(&looping_arpeggio(2));

    assert!(
        status_line(&app).starts_with("! EXPORTED TO GAME: 1 LOSS."),
        "{}",
        status_line(&app)
    );
    assert_eq!(
        log_items(&mut app),
        ["PHRASE 00 STEP 02 LOSES ITS ARPEGGIO ON REPEATS ENTER GO TO NOTE"]
    );
}

#[test]
fn an_arpeggio_whose_repeats_start_in_phase_is_not_a_loss() {
    let app = exported_in_app(&looping_arpeggio(4));

    assert!(
        status_line(&app).starts_with("EXPORTED TO GAME: 0 LOSSES."),
        "{}",
        status_line(&app)
    );
}
