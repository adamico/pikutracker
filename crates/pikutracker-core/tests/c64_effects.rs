mod c64_support;
mod picotron_support;
mod support;

use c64_support::{
    GoatSong, REST, SONG_NAME, TEMPO, THIS_VOICE_ONLY, c64_export_requests, exported_in_app,
    exported_song, log_items, row, with_c64_target,
};
use picotron_support::project_playing;
use pikutracker_core::app::{Action, App, Direction, KeyContext, layout};
use pikutracker_core::project::{PhraseId, Project, Step};
use support::{pane_text, status_line};

const PORTAMENTO_DOWN: u8 = 2;
const TONE_PORTAMENTO: u8 = 3;
const VIBRATO: u8 = 4;
const WAVE_POINTER: u8 = 8;

const SLIDE: u8 = 1;
const VIBRATO_EFFECT: u8 = 2;
const DROP: u8 = 3;
const FADE_IN: u8 = 4;
const FADE_OUT: u8 = 5;
const ARP_FAST: u8 = 6;
const ARP_SLOW: u8 = 7;

fn with_effect(pitch: u8, volume: u8, effect: u8) -> Step {
    Step::new(pitch, 0, volume, effect).unwrap()
}

fn plain(pitch: u8) -> Step {
    with_effect(pitch, 5, 0)
}

fn sized(mut project: Project, id: u8, speed: i32, length: usize) -> Project {
    let phrase = project.phrase_mut(PhraseId::new(id));
    phrase.set_speed(speed);
    phrase.set_length(length as i32);
    project
}

fn one_phrase_at(speed: i32, steps: &[Step]) -> Project {
    let project = project_playing(&[(0, steps)], &[[Some(0), None, None, None]]);
    sized(project, 0, speed, steps.len())
}

fn first_pattern(song: &GoatSong) -> &[c64_support::PatternRow] {
    song.voice_patterns(0, 0)[0]
}

#[test]
fn vibrato_is_command_4_on_one_fixed_speed_table_entry() {
    let song = exported_song(one_phrase_at(
        16,
        &[
            plain(12),
            with_effect(14, 5, VIBRATO_EFFECT),
            with_effect(16, 5, VIBRATO_EFFECT),
        ],
    ));

    assert_eq!(
        first_pattern(&song),
        [
            row(0x84, 1, TEMPO, THIS_VOICE_ONLY | 16),
            row(0x86, 1, VIBRATO, 1),
            row(0x88, 1, VIBRATO, 1),
        ]
    );
    assert_eq!(song.speed_table.rows, [(0x86, 0x04)]);
}

#[test]
fn a_held_note_takes_up_vibrato_and_snaps_back_to_its_pitch_when_it_ends() {
    let song = exported_song(one_phrase_at(
        16,
        &[
            plain(12),
            with_effect(12, 5, VIBRATO_EFFECT),
            plain(12),
            plain(12),
        ],
    ));

    assert_eq!(
        first_pattern(&song),
        [
            row(0x84, 1, TEMPO, THIS_VOICE_ONLY | 16),
            row(REST, 0, VIBRATO, 1),
            row(REST, 0, TONE_PORTAMENTO, 0),
            row(REST, 0, 0, 0),
        ]
    );
}

#[test]
fn slide_is_a_toneportamento_from_the_note_before_that_lands_by_the_end_of_its_step() {
    let song = exported_song(one_phrase_at(16, &[plain(12), with_effect(19, 5, SLIDE)]));

    assert_eq!(
        first_pattern(&song),
        [
            row(0x84, 1, TEMPO, THIS_VOICE_ONLY | 16),
            row(0x8B, 0, TONE_PORTAMENTO, 1),
        ]
    );
    assert_eq!(song.speed_table.rows, [(0x00, 0x4A)]);
}

#[test]
fn a_slide_with_no_note_before_it_plays_its_note_and_is_a_loss_that_jumps_to_it() {
    let mut app = exported_in_app(one_phrase_at(
        16,
        &[plain(12), with_effect(12, 0, 0), with_effect(19, 5, SLIDE)],
    ));

    assert!(
        status_line(&app).starts_with("! EXPORTED TO MUSIC.SNG: 1 LOSS."),
        "{}",
        status_line(&app)
    );
    assert_eq!(log_items(&app), ["PHRASE 00 LOSES SLIDE ENTER GO TO NOTE"]);
    app.apply(Action::FocusNext);
    app.apply(Action::Move(Direction::Down));
    app.apply(Action::Confirm);
    assert_eq!(app.key_context(), KeyContext::PhrasePitch);
    assert!(pane_text(&app, layout::PHRASE, 0).starts_with("PHRASE 00"));
}

#[test]
fn drop_is_a_portamento_down_that_ends_its_step_as_low_as_pico_8s_last_tick() {
    let song = exported_song(one_phrase_at(16, &[plain(12), with_effect(24, 5, DROP)]));

    assert_eq!(
        first_pattern(&song),
        [
            row(0x84, 1, TEMPO, THIS_VOICE_ONLY | 16),
            row(0x90, 1, PORTAMENTO_DOWN, 1),
        ]
    );
    assert_eq!(song.speed_table.rows, [(0x01, 0x1F)]);
}

#[test]
fn a_drop_on_the_pitch_sounding_plays_its_note_again() {
    let song = exported_song(one_phrase_at(16, &[plain(12), with_effect(12, 5, DROP)]));

    assert_eq!(first_pattern(&song)[1], row(0x84, 1, PORTAMENTO_DOWN, 1));
}

#[test]
fn fade_in_and_fade_out_play_on_instruments_with_an_attack_or_release_as_long_as_their_step() {
    let song = exported_song(one_phrase_at(
        16,
        &[
            with_effect(12, 7, FADE_IN),
            with_effect(12, 7, FADE_OUT),
            plain(14),
        ],
    ));

    let instruments: Vec<(u8, u8, u8)> = song
        .instruments
        .iter()
        .map(|instrument| {
            (
                instrument.attack_decay,
                instrument.sustain_release,
                instrument.wave_pointer,
            )
        })
        .collect();
    assert_eq!(
        instruments,
        [(0x00, 0xB0, 1), (0x80, 0xF0, 1), (0x00, 0xF4, 3)]
    );
    assert_eq!(
        song.wave_table.rows,
        [
            (0x11, 0x00),
            (0xFF, 0x00),
            (0x11, 0x00),
            (0x10, 0x80),
            (0xFF, 0x00),
        ]
    );
    assert_eq!(
        first_pattern(&song),
        [
            row(0x84, 2, TEMPO, THIS_VOICE_ONLY | 16),
            row(0x84, 3, 0, 0),
            row(0x86, 1, 0, 0),
        ]
    );
}

fn playing_64_voicings_with_fades() -> Project {
    let mut steps: Vec<Step> = Vec::new();
    for instrument in [0, 2, 3, 4, 6] {
        for volume in 1..=7 {
            steps.extend([Step::new(12, instrument, volume, 0).unwrap(); 3]);
        }
    }
    for instrument in [0, 2] {
        for volume in 1..=7 {
            steps.extend([Step::new(12, instrument, volume, FADE_IN).unwrap(); 3]);
            if (instrument, volume) != (0, 2) {
                steps.extend([Step::new(12, instrument, volume, FADE_OUT).unwrap(); 3]);
            }
        }
    }
    steps.extend([Step::new(12, 3, 5, FADE_IN).unwrap(); 3]);
    steps.push(with_effect(12, 2, FADE_OUT));
    let steps: Vec<Step> = steps
        .iter()
        .enumerate()
        .map(|(index, step)| {
            Step::new(
                12 + (index % 2) as u8,
                step.instrument(),
                step.volume(),
                step.effect(),
            )
            .unwrap()
        })
        .collect();
    let phrases: Vec<(u8, &[Step])> = steps
        .chunks(32)
        .enumerate()
        .map(|(id, steps)| (id as u8, steps))
        .collect();
    let song: Vec<[Option<u8>; 4]> = phrases
        .iter()
        .map(|(id, _)| [Some(*id), None, None, None])
        .collect();
    let mut project = project_playing(&phrases, &song);
    for (id, steps) in &phrases {
        project = sized(project, *id, 16, steps.len());
    }
    project
}

#[test]
fn fade_variants_share_the_63_instruments_and_fold_into_the_nearest_volume_of_the_same_fade() {
    let app = exported_in_app(playing_64_voicings_with_fades());

    assert_eq!(
        log_items(&app),
        ["INSTRUMENT 0 AT VOLUME 2 PLAYS AT VOLUME 3 ENTER GO TO NOTE"]
    );
    let song = exported_song(playing_64_voicings_with_fades());
    assert_eq!(song.instruments.len(), 63);
    let played = song.voice_patterns(0, 0).concat();
    let last = played.iter().rev().find(|row| row.instrument != 0).unwrap();
    let folded = song.instruments[usize::from(last.instrument) - 1].clone();
    assert_eq!(folded.sustain_release, 0x64);
}

fn arpeggio_after_plain_steps(speed: i32, effect: u8) -> Project {
    one_phrase_at(
        speed,
        &[
            plain(0),
            plain(1),
            plain(2),
            plain(3),
            with_effect(12, 5, effect),
            with_effect(16, 5, effect),
            with_effect(19, 5, effect),
            with_effect(24, 5, effect),
        ],
    )
}

#[test]
fn a_fast_arpeggio_is_a_wavetable_over_its_group_of_4_steps_at_4_ticks_a_pitch_above_speed_8() {
    let song = exported_song(arpeggio_after_plain_steps(16, ARP_FAST));

    assert_eq!(
        song.wave_table.rows[2..],
        [
            (0x11, 0x00),
            (0x02, 0x04),
            (0x03, 0x07),
            (0x03, 0x0C),
            (0x03, 0x00),
            (0x03, 0x04),
            (0xFF, 0x05),
        ]
    );
    assert_eq!(
        first_pattern(&song)[4..],
        [
            row(0x84, 1, WAVE_POINTER, 3),
            row(REST, 0, 0, 0),
            row(REST, 0, 0, 0),
            row(REST, 0, 0, 0),
        ]
    );
    assert_eq!(song.speed_table.rows, []);
}

#[test]
fn a_slow_arpeggio_keeps_pico_8s_phase_of_8_ticks_a_pitch_above_speed_8() {
    let song = exported_song(arpeggio_after_plain_steps(9, ARP_SLOW));

    assert_eq!(
        song.wave_table.rows[2..],
        [
            (0x11, 0x00),
            (0x02, 0x04),
            (0x07, 0x07),
            (0x07, 0x0C),
            (0x07, 0x00),
            (0x07, 0x04),
            (0xFF, 0x05),
        ]
    );
}

#[test]
fn the_same_arpeggio_at_another_key_shares_its_wavetable_relative_to_the_note_row() {
    let chord = |root: u8| {
        [root, root + 4, root + 7, root + 12].map(|pitch| with_effect(pitch, 5, ARP_FAST))
    };
    let steps: Vec<Step> = [plain(0), plain(1), plain(2), plain(3)]
        .into_iter()
        .chain(chord(12))
        .chain(chord(17))
        .collect();
    let song = exported_song(one_phrase_at(16, &steps));

    assert_eq!(
        song.wave_table.rows[2..],
        [
            (0x11, 0x00),
            (0x02, 0x04),
            (0x03, 0x07),
            (0x03, 0x0C),
            (0x03, 0x00),
            (0x03, 0x04),
            (0xFF, 0x05),
        ]
    );
    let quiet = row(REST, 0, 0, 0);
    assert_eq!(
        first_pattern(&song)[4..],
        [
            row(0x84, 1, WAVE_POINTER, 3),
            quiet,
            quiet,
            quiet,
            row(0x89, 1, WAVE_POINTER, 3),
            quiet,
            quiet,
            quiet,
        ]
    );
}

#[test]
fn an_effect_on_a_row_that_sets_the_tempo_is_a_loss_and_the_tempo_is_kept() {
    let app = exported_in_app(one_phrase_at(16, &[with_effect(12, 5, VIBRATO_EFFECT)]));

    assert_eq!(
        log_items(&app),
        ["PHRASE 00 LOSES VIBRATO ENTER GO TO NOTE"]
    );
}

#[test]
fn an_effect_on_a_chain_rows_first_step_is_kept_when_its_voice_is_already_at_that_tempo() {
    let mut project = project_playing(
        &[
            (0, &[plain(12), plain(14)]),
            (1, &[with_effect(16, 5, VIBRATO_EFFECT), plain(17)]),
        ],
        &[[Some(0), None, None, None], [Some(1), None, None, None]],
    );
    project = sized(sized(project, 0, 16, 2), 1, 16, 2);

    let song = exported_song(project);

    assert_eq!(
        song.voice_patterns(0, 0)[1],
        [row(0x88, 1, VIBRATO, 1), row(0x89, 1, 0, 0)]
    );
}

fn refused(project: Project) -> App {
    let mut app = with_c64_target(project, SONG_NAME);
    assert_eq!(c64_export_requests(&mut app), []);
    assert!(
        status_line(&app).contains("EXPORT FAILED: 1 PROBLEM"),
        "{}",
        status_line(&app)
    );
    app
}

fn one_phrase_a_song_row(phrases: &[(u8, Vec<Step>)], speed: i32) -> Project {
    let borrowed: Vec<(u8, &[Step])> = phrases
        .iter()
        .map(|(id, steps)| (*id, &steps[..]))
        .collect();
    let song: Vec<[Option<u8>; 4]> = phrases
        .iter()
        .map(|(id, _)| [Some(*id), None, None, None])
        .collect();
    let mut project = project_playing(&borrowed, &song);
    for (id, steps) in phrases {
        project = sized(project, *id, speed, steps.len());
    }
    project
}

#[test]
fn slides_needing_more_than_255_speed_table_rows_are_refused() {
    let phrases: Vec<(u8, Vec<Step>)> = (0..20)
        .map(|id| {
            let mut steps = vec![plain(0)];
            for top in 48..63 {
                steps.extend([with_effect(top, 5, SLIDE), with_effect(0, 5, SLIDE)]);
            }
            (id, steps)
        })
        .collect();
    let mut project = one_phrase_a_song_row(&phrases, 16);
    for (id, steps) in &phrases {
        project = sized(project, *id, 3 + i32::from(*id), steps.len());
    }

    let app = refused(project);

    let items = log_items(&app);
    assert_eq!(items.len(), 1);
    assert!(
        items[0].contains("SPEEDTABLE ROWS, GOATTRACKER HOLDS 255"),
        "{items:?}"
    );
}

#[test]
fn past_255_wavetable_rows_the_last_arpeggios_placed_are_dropped_as_a_loss_per_phrase() {
    let arpeggios = (0..6).map(|key| {
        let steps = (0..8)
            .flat_map(|group| {
                let root = key * 8 + group;
                [root, root + 1 + group, root + 9 + key, root + 16]
                    .map(|pitch| with_effect(pitch, 5, ARP_FAST))
            })
            .collect();
        (key + 1, steps)
    });
    let phrases: Vec<(u8, Vec<Step>)> =
        [(0, vec![plain(0)])].into_iter().chain(arpeggios).collect();
    let project = one_phrase_a_song_row(&phrases, 16);

    let song = exported_song(project.clone());

    assert_eq!(song.wave_table.rows.len(), 2 + 7 * (8 * 4 + 4));
    let started = |row: usize| {
        song.voice_patterns(0, 0)[row]
            .iter()
            .filter(|played| played.command == WAVE_POINTER)
            .count()
    };
    assert_eq!(started(4), 8);
    assert_eq!(started(5), 4);
    assert_eq!(started(6), 0);
    assert_eq!(
        log_items(&exported_in_app(project)),
        [
            "PHRASE 05 LOSES ARP FAST ENTER GO TO NOTE",
            "PHRASE 06 LOSES ARP FAST ENTER GO TO NOTE",
        ]
    );
}

#[test]
fn effects_that_pack_a_pattern_past_256_bytes_are_refused() {
    let mut project = project_playing(
        &[
            (0, &[with_effect(12, 5, VIBRATO_EFFECT), plain(14)]),
            (1, &[plain(24), plain(26)]),
        ],
        &[[Some(0), Some(1), None, None]],
    );
    project = sized(sized(project, 0, 3, 2), 1, 192, 2);
    project.phrase_mut(PhraseId::new(0)).set_loop(0, 2);

    let app = refused(project);

    let items = log_items(&app);
    assert_eq!(items.len(), 1);
    assert!(
        items[0].starts_with("PHRASE 00 ON T1 PACKS INTO"),
        "{items:?}"
    );
}
