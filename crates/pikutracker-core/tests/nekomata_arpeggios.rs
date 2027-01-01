mod nekomata_support;
mod picotron_support;
mod support;

use nekomata_support::projects::exported_in_app;
use nekomata_support::song::{NekomataSong, REST, TIE, TimedStep};
use nekomata_support::{Disk, GAME, exported, in_game, log_items, nekomata_export_into, opened};
use picotron_support::{note, project_playing};
use pikutracker_core::project::{ChainEntry, ChainId, PhraseId, Project, Step};
use support::status_line;

const SONG: &str = "songs/song.lua";
const SLIDE: u8 = 1;
const VIBRATO: u8 = 2;
const FADE_IN: u8 = 4;
const ARP_FAST: u8 = 6;
const ARP_SLOW: u8 = 7;
const NEKOMATA_TICKS_PER_STEP: f64 = 6.0;
const UP_AND_DOWN: u8 = 2;
const A_QUARTER_TICK: f64 = 0.25 + 1e-9;
const FOUR_PITCHES: [u8; 4] = [24, 29, 33, 40];
const THREE_PITCHES: [u8; 4] = [24, 28, 31, 28];

fn with_effect(pitch: u8, volume: u8, effect: u8) -> Step {
    Step::new(pitch, 2, volume, effect).unwrap()
}

fn arpeggio(effect: u8, pitches: [u8; 4]) -> Vec<Step> {
    pitches.map(|pitch| with_effect(pitch, 5, effect)).to_vec()
}

fn at_speed(speed: i32, steps: &[Step]) -> Project {
    let mut project = project_playing(&[(0, steps)], &[[Some(0), None, None, None]]);
    let phrase = project.phrase_mut(PhraseId::new(0));
    phrase.set_speed(speed);
    phrase.set_length(steps.len() as i32);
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

fn song(project: &Project) -> NekomataSong {
    exported(project).song(&in_game(SONG))
}

fn song_that_loses_nothing(project: &Project) -> NekomataSong {
    let mut disk = Disk::nekomata_project();
    let mut app = opened(project, "song.ptrk", &mut disk);
    nekomata_export_into(&mut app, &mut disk, GAME);
    assert!(
        status_line(&app).starts_with("EXPORTED TO GAME: 0 LOSSES."),
        "{}",
        status_line(&app)
    );
    disk.song(&in_game(SONG))
}

#[derive(Clone, Debug, PartialEq)]
struct PitchStart {
    tick: f64,
    note: String,
    is_struck: bool,
}

fn argument(step: &TimedStep, command: &str) -> Option<u8> {
    let digits = step
        .commands
        .iter()
        .find_map(|written| written.strip_prefix(command))?;
    Some(u8::from_str_radix(digits, 16).unwrap())
}

fn pitch_starts(steps: &[TimedStep]) -> Vec<PitchStart> {
    let nekomata_tick = steps[0].ticks / NEKOMATA_TICKS_PER_STEP;
    let end = steps.last().map_or(0.0, |step| step.tick + step.ticks);
    let notes: Vec<&TimedStep> = steps.iter().filter(|step| step.note != TIE).collect();
    let mut starts = Vec::new();
    for (index, step) in notes.iter().enumerate() {
        let start = PitchStart {
            tick: step.tick + f64::from(argument(step, "DEL").unwrap_or(0)) * nekomata_tick,
            note: step.note.clone(),
            is_struck: step.note != REST && argument(step, "PSL").is_none(),
        };
        let until = notes.get(index + 1).map_or(end, |next| next.tick);
        if let Some(intervals) = argument(step, "ARP") {
            let arc = argument(step, "ARC").unwrap();
            assert_eq!(arc >> 4, UP_AND_DOWN);
            let base = pitch_named(&step.note);
            let walked = [0, intervals >> 4, intervals & 0xF, intervals >> 4];
            for (nth, interval) in walked.iter().cycle().enumerate().skip(1) {
                let tick = start.tick + (nth * usize::from(arc & 0xF)) as f64 * nekomata_tick;
                if tick > until - 1e-6 {
                    break;
                }
                starts.push(PitchStart {
                    tick,
                    note: note_name(base + interval),
                    is_struck: false,
                });
            }
        }
        starts.push(start);
    }
    starts.sort_by(|left, right| left.tick.total_cmp(&right.tick));
    starts
}

fn pitch_named(name: &str) -> u8 {
    (0..64).find(|&pitch| note_name(pitch) == name).unwrap()
}

fn heard_at(starts: &[PitchStart], tick: f64) -> &str {
    starts
        .iter()
        .rev()
        .find(|start| start.tick <= tick)
        .map_or(REST, |start| &start.note)
}

fn note_name(pitch: u8) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    format!("{}{}", NAMES[usize::from(pitch % 12)], pitch / 12 + 2)
}

fn pico_8_ticks_per_pitch(effect: u8, speed: i32) -> usize {
    match (effect, speed <= 8) {
        (ARP_FAST, true) => 2,
        (ARP_SLOW, false) => 8,
        _ => 4,
    }
}

fn assert_heard(
    steps: &[TimedStep],
    ticks: std::ops::Range<usize>,
    pico_8_pitch: impl Fn(usize) -> u8,
    what: &str,
) {
    let starts = pitch_starts(steps);
    for tick in ticks {
        let expected = note_name(pico_8_pitch(tick));
        for within in [A_QUARTER_TICK, 1.0 - A_QUARTER_TICK] {
            assert_eq!(
                heard_at(&starts, tick as f64 + within),
                expected,
                "{what}, tick {tick}: {starts:?}"
            );
        }
    }
}

#[test]
fn an_arpeggio_of_four_pitches_plays_each_one_without_a_new_attack_and_is_no_loss() {
    let project = at_speed(16, &arpeggio(ARP_FAST, FOUR_PITCHES));

    let starts = pitch_starts(&song_that_loses_nothing(&project).timed_steps(0, 0));

    let heard: Vec<(f64, &str, bool)> = starts
        .iter()
        .take(6)
        .map(|start| (start.tick.round(), start.note.as_str(), start.is_struck))
        .collect();
    assert_eq!(
        heard,
        [
            (0.0, "C4", true),
            (4.0, "F4", false),
            (8.0, "A4", false),
            (12.0, "E5", false),
            (16.0, "C4", false),
            (20.0, "F4", false),
        ]
    );
}

#[test]
fn an_arpeggio_of_four_pitches_changes_on_the_trackers_ticks_at_any_speed() {
    for effect in [ARP_FAST, ARP_SLOW] {
        for speed in [1, 2, 3, 5, 7, 8, 9, 11, 16, 24, 30, 32, 48, 64, 255] {
            let mut steps = arpeggio(effect, FOUR_PITCHES);
            steps.extend(arpeggio(effect, FOUR_PITCHES));
            let project = at_speed(speed, &steps);
            let song = song_that_loses_nothing(&project);
            let what = format!("effect {effect} at speed {speed}");

            assert_heard(
                &song.timed_steps(0, 0),
                0..8 * speed as usize,
                |tick| FOUR_PITCHES[tick / pico_8_ticks_per_pitch(effect, speed) % 4],
                &what,
            );
            assert!(
                (song.row_ticks(0) - 8.0 * f64::from(speed)).abs() < 1e-6,
                "{what}"
            );
        }
    }
}

#[test]
fn an_arpeggio_whose_rate_is_between_two_arps_plays_its_own_pitches() {
    for (effect, speed) in [
        (ARP_FAST, 5),
        (ARP_FAST, 7),
        (ARP_FAST, 8),
        (ARP_FAST, 11),
        (ARP_FAST, 16),
        (ARP_SLOW, 1),
        (ARP_FAST, 32),
    ] {
        let project = at_speed(speed, &arpeggio(effect, THREE_PITCHES));

        assert_heard(
            &song_that_loses_nothing(&project).timed_steps(0, 0),
            0..4 * speed as usize,
            |tick| THREE_PITCHES[tick / pico_8_ticks_per_pitch(effect, speed) % 4],
            &format!("effect {effect} at speed {speed}"),
        );
    }
}

#[test]
fn an_arpeggio_in_a_phrase_loop_changes_on_the_trackers_ticks_on_every_repeat() {
    for (pitches, effect, speed, start, end) in [
        (THREE_PITCHES, ARP_FAST, 2, 2, 8),
        (THREE_PITCHES, ARP_FAST, 2, 1, 4),
        (THREE_PITCHES, ARP_FAST, 7, 1, 8),
        (THREE_PITCHES, ARP_SLOW, 8, 3, 8),
        (FOUR_PITCHES, ARP_FAST, 16, 2, 5),
        (FOUR_PITCHES, ARP_SLOW, 12, 1, 7),
        (FOUR_PITCHES, ARP_FAST, 64, 1, 2),
    ] {
        let mut steps = arpeggio(effect, pitches);
        steps.extend(arpeggio(effect, pitches));
        let project = looping(at_speed(speed, &steps), start, end);
        let project = beside_a_row_of(project, speed, 32);
        let (first, last) = ((start * speed) as usize, (end * speed) as usize);

        assert_heard(
            &song_that_loses_nothing(&project).timed_steps(0, 0),
            0..32 * speed as usize,
            |tick| {
                let position = if tick < last {
                    tick
                } else {
                    first + (tick - last) % (last - first)
                };
                pitches[position / pico_8_ticks_per_pitch(effect, speed) % 4]
            },
            &format!("{pitches:?} at speed {speed}, loop {start} to {end}"),
        );
    }
}

#[test]
fn an_arpeggio_followed_by_a_note_in_a_phrase_loop_plays_again_on_every_repeat() {
    let mut steps = arpeggio(ARP_FAST, THREE_PITCHES);
    steps.push(note(12, 2, 5));
    let project = beside_a_row_of(looping(at_speed(8, &steps), 1, 5), 8, 32);

    assert_heard(
        &song_that_loses_nothing(&project).timed_steps(0, 0),
        0..256,
        |tick| {
            let position = if tick < 40 {
                tick
            } else {
                8 + (tick - 40) % 32
            };
            if position < 32 {
                THREE_PITCHES[position / 2 % 4]
            } else {
                12
            }
        },
        "loop",
    );
}

#[test]
fn an_arpeggio_that_one_arp_plays_exactly_keeps_one_nekomata_step_per_step() {
    let twice = |pitches: [u8; 4]| [arpeggio(ARP_FAST, pitches), arpeggio(ARP_FAST, pitches)];
    for project in [
        at_speed(12, &twice(THREE_PITCHES).concat()),
        looping(at_speed(2, &twice(THREE_PITCHES).concat()), 4, 8),
        looping(at_speed(2, &twice([24, 31, 24, 31]).concat()), 2, 8),
    ] {
        let song = song_that_loses_nothing(&project);
        let steps = &song.phrase_at(0, 0).unwrap().steps;

        assert_eq!(steps.len(), 8);
        assert!(steps[0].commands[0].starts_with("ARP"), "{steps:?}");
        assert!(steps[1..].iter().all(|step| step.note == TIE), "{steps:?}");
    }
}

#[test]
fn each_step_of_an_arpeggio_keeps_its_volume_and_a_silent_one_rests() {
    for speed in [7, 9, 16] {
        let mut steps = arpeggio(ARP_FAST, FOUR_PITCHES);
        steps[1].set_volume(2);
        steps[2].set_volume(0);

        let timed = song(&at_speed(speed, &steps)).timed_steps(0, 0);

        for (index, volume) in [5.0, 2.0, 0.0, 5.0].into_iter().enumerate() {
            let (start, end) = (index as i32 * speed, (index as i32 + 1) * speed);
            let written: Vec<&TimedStep> = timed
                .iter()
                .filter(|step| {
                    step.tick > f64::from(start) - 1e-6 && step.tick < f64::from(end) - 1e-6
                })
                .collect();
            assert!(!written.is_empty());
            assert!(
                written
                    .iter()
                    .all(|step| (step.volume - volume / 7.0).abs() < 1e-9),
                "speed {speed} step {index}: {written:?}"
            );
            assert_eq!(argument(written[0], "DEL"), None, "{written:?}");
        }
        let starts = pitch_starts(&timed);
        assert!(
            starts
                .iter()
                .any(|start| start.tick.round() == f64::from(3 * speed) && start.is_struck),
            "{starts:?}"
        );
        let heard = f64::from(3 * speed) + 0.5;
        let phase = 3 * speed as usize / pico_8_ticks_per_pitch(ARP_FAST, speed) % 4;
        assert_eq!(heard_at(&starts, heard), note_name(FOUR_PITCHES[phase]));
    }
}

#[test]
fn a_fade_at_speed_2_is_heard_beside_a_slow_arpeggio_or_a_vibrato() {
    let fade = with_effect(24, 7, FADE_IN);
    let mut beside_arpeggio = arpeggio(ARP_SLOW, THREE_PITCHES);
    beside_arpeggio.push(fade);
    let beside_vibrato = vec![with_effect(24, 5, VIBRATO), fade];
    for steps in [beside_arpeggio, beside_vibrato] {
        let project = at_speed(2, &steps);

        let timed = song_that_loses_nothing(&project).timed_steps(0, 0);

        let faded: Vec<f64> = timed[timed.len() - 2..]
            .iter()
            .map(|step| step.volume)
            .collect();
        assert_eq!(faded, [0.0, 0.5]);
    }
}

#[test]
fn a_cut_arpeggio_plays_up_to_the_end_of_its_chain_row() {
    let mut steps = arpeggio(ARP_FAST, FOUR_PITCHES);
    steps.extend(arpeggio(ARP_FAST, FOUR_PITCHES));
    for (row_speed, row_steps) in [(1, 3), (1, 21), (3, 21), (1, 32)] {
        let project = looping(at_speed(16, &steps), 0, 8);
        let project = beside_a_row_of(project, row_speed, row_steps);
        let ticks = (row_speed * row_steps) as usize;
        let song = song(&project);

        assert!((song.row_ticks(0) - ticks as f64).abs() < 1e-6);
        assert_heard(
            &song.timed_steps(0, 0),
            0..ticks,
            |tick| FOUR_PITCHES[tick / 4 % 4],
            &format!("row of {ticks} ticks"),
        );
    }
}

#[test]
fn a_slide_beside_a_slow_step_arpeggio_still_lasts_its_step() {
    let mut steps = arpeggio(ARP_FAST, FOUR_PITCHES);
    steps.push(with_effect(12, 5, SLIDE));

    let timed = song(&at_speed(160, &steps)).timed_steps(0, 0);

    let slide = timed.iter().find(|step| step.note == "C3").unwrap();
    let ticks = f64::from(argument(slide, "PSL").unwrap()) * slide.ticks / NEKOMATA_TICKS_PER_STEP;
    assert!((ticks - 160.0).abs() < 1e-6, "{ticks}");
}

#[test]
fn an_arpeggio_too_fine_for_the_loop_start_hop_reaches_is_a_loss_at_its_step() {
    let steps = arpeggio(ARP_FAST, FOUR_PITCHES).repeat(5);
    let project = looping(at_speed(64, &steps), 16, 20);

    let mut disk = Disk::nekomata_project();
    let mut app = opened(&project, "song.ptrk", &mut disk);
    nekomata_export_into(&mut app, &mut disk, GAME);

    assert_eq!(
        log_items(&mut app),
        ["PHRASE 00 STEP 00 LOSES ITS ARPEGGIO ENTER GO TO NOTE"]
    );
}

#[test]
fn a_cut_arpeggio_of_more_than_999_nekomata_steps_is_no_loss() {
    let steps = arpeggio(ARP_FAST, FOUR_PITCHES).repeat(8);
    let project = beside_a_row_of(looping(at_speed(200, &steps), 0, 32), 180, 32);

    let song = song_that_loses_nothing(&project);

    let timed = song.timed_steps(0, 0);
    assert!(timed.len() > 999, "{}", timed.len());
    let starts = pitch_starts(&timed);
    assert_eq!(starts.len(), 180 * 32 / 4);
    assert!(song.cell(0, 0).unwrap().len() <= 8);
}

#[test]
fn an_arpeggio_above_speed_28_is_a_loss_when_the_repeats_of_a_loop_to_the_last_step_differ() {
    let mut steps = arpeggio(ARP_FAST, FOUR_PITCHES).repeat(8);
    steps[28..].fill(Step::default());
    let losses = |speed| {
        let project = looping(at_speed(speed, &steps), 1, 32);
        log_items(&mut exported_in_app(&project).0)
    };

    assert_eq!(losses(28), Vec::<String>::new());
    assert_eq!(
        losses(29),
        ["PHRASE 00 STEP 00 LOSES ITS ARPEGGIO ENTER GO TO NOTE"]
    );
}
