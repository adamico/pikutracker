mod support;

use pikutracker_core::cart::Cart;
use pikutracker_core::export::export;
use pikutracker_core::project::{
    Chain, ChainEntry, ChainId, Claim, CustomInstrument, InstrumentSound, PhraseId, Project,
    SfxInstrument, SongRowMarks, Step, TRACKS, WaveformInstrument,
};
use pikutracker_core::synth::SAMPLES_PER_TICK;
use support::{HEADER, assert_same_samples, render_music, render_song};

const SFX_INSTRUMENT: u8 = 0x0C;
const WAVEFORM_INSTRUMENT: u8 = 0x09;
const FIRST_PATTERN: u8 = 12;
const TAIL_TICKS: usize = 40;
const SLIDE: u8 = 1;

fn write_phrase(project: &mut Project, id: u8, length: i32, speed: i32, instruments: &[u8]) {
    let phrase = project.phrase_mut(PhraseId::new(id));
    phrase.set_length(length);
    phrase.set_speed(speed);
    for index in 0..32 {
        let pitch = 20 + (index * 5 % 17) as u8;
        let effect = if index % 6 == 4 { 2 } else { 0 };
        let (instrument, volume) = if index % 2 == 0 {
            (instruments[index / 2 % instruments.len()], 2)
        } else {
            (0, 0)
        };
        *phrase.step_mut(index) = Step::new(pitch, instrument, volume, effect).unwrap();
    }
}

fn plays(phrase: u8) -> Option<ChainEntry> {
    Some(ChainEntry::new(PhraseId::new(phrase)))
}

fn loop_from(project: &mut Project, phrase: u8, start: i32) {
    let phrase = project.phrase_mut(PhraseId::new(phrase));
    let end = phrase.length() as i32;
    phrase.set_loop(start, end);
}

fn transposed(phrase: u8, semitones: i32) -> Option<ChainEntry> {
    let mut entry = ChainEntry::new(PhraseId::new(phrase));
    entry.set_transpose(semitones);
    Some(entry)
}

fn place_song_row(
    project: &mut Project,
    song_row: usize,
    chain_rows: &[[Option<ChainEntry>; TRACKS]],
) {
    for track in 0..TRACKS {
        let mut chain = Chain::default();
        for (chain_row, entries) in chain_rows.iter().enumerate() {
            *chain.entry_mut(chain_row) = entries[track];
        }
        let id = ChainId::new((song_row * TRACKS + track) as u8);
        *project.chain_mut(id) = chain;
        project.set_song_cell(song_row, track, Some(id));
    }
}

fn instrumented_project() -> Project {
    let mut project = Project::new();
    let mut sfx = SfxInstrument {
        steps: vec![
            Step::new(24, 3, 5, 0).unwrap(),
            Step::new(31, 1, 4, 0).unwrap(),
            Step::new(36, 0, 6, 0).unwrap(),
            Step::new(28, 5, 3, 0).unwrap(),
        ],
        speed: 2,
        loop_start: 0,
        loop_end: 4,
        ..SfxInstrument::default()
    };
    sfx.filters.set_dampen(1);
    project.set_custom_instrument(
        SFX_INSTRUMENT,
        Some(CustomInstrument {
            name: None,
            sound: InstrumentSound::Sfx(sfx),
        }),
    );
    let wave = WaveformInstrument {
        samples: std::array::from_fn(|index| (index as i32 * 4 - 128) as i8),
        detune: 1,
        ..WaveformInstrument::default()
    };
    project.set_custom_instrument(
        WAVEFORM_INSTRUMENT,
        Some(CustomInstrument {
            name: None,
            sound: InstrumentSound::Waveform(wave),
        }),
    );
    project
}

fn assert_exports_sample_for_sample(project: &Project, song_ticks: usize) {
    assert_exports_sample_for_sample_from(project, FIRST_PATTERN, song_ticks);
}

fn assert_exports_sample_for_sample_from(project: &Project, first_pattern: u8, song_ticks: usize) {
    let claim = Claim {
        sfx: (0..8).chain(10..30).collect(),
        first_and_last_pattern: Some((first_pattern, 30)),
    };
    let original = format!("{HEADER}__lua__\nprint(1)\n");

    let exported = export(project, &claim, original.as_bytes()).unwrap();

    let cart = Cart::read(&exported.cart_bytes).unwrap();
    let samples = (song_ticks + TAIL_TICKS) * SAMPLES_PER_TICK as usize;
    assert_same_samples(
        &render_music(&cart, first_pattern, samples),
        &render_song(project.clone(), samples),
    );
}

#[test]
fn every_kind_of_chain_row_plays_the_same_after_export() {
    let mut project = instrumented_project();
    write_phrase(&mut project, 0, 8, 6, &[0, 3]);
    write_phrase(&mut project, 1, 16, 6, &[2, 4, 1]);
    write_phrase(&mut project, 2, 4, 6, &[SFX_INSTRUMENT, 0x0E]);
    write_phrase(&mut project, 3, 16, 3, &[WAVEFORM_INSTRUMENT, 5]);
    write_phrase(&mut project, 4, 8, 8, &[1]);
    write_phrase(&mut project, 5, 6, 8, &[3, 0]);
    write_phrase(&mut project, 6, 16, 8, &[4]);
    write_phrase(&mut project, 7, 4, 8, &[2]);
    write_phrase(&mut project, 8, 32, 5, &[0, SFX_INSTRUMENT]);
    let shorter_left_of_longest_then_looping_then_shorter =
        [plays(0), plays(1), plays(2), plays(3)];
    let every_phrase_looping = [plays(4), plays(5), None, None];
    let timed_by_t4_with_shorter_left_of_an_empty_channel = [plays(7), None, plays(2), plays(6)];
    let only_t4_plays = [None, None, None, plays(4)];
    loop_from(&mut project, 2, 1);
    loop_from(&mut project, 4, 0);
    loop_from(&mut project, 5, 2);
    place_song_row(
        &mut project,
        0,
        &[
            shorter_left_of_longest_then_looping_then_shorter,
            every_phrase_looping,
            timed_by_t4_with_shorter_left_of_an_empty_channel,
            only_t4_plays,
        ],
    );
    place_song_row(
        &mut project,
        1,
        &[[plays(0), transposed(8, 5), plays(8), None]],
    );

    let song_row_0_ticks = 96 + 64 + 128 + 64;
    let song_row_1_ticks = 160;
    assert_exports_sample_for_sample(&project, song_row_0_ticks + song_row_1_ticks);
}

#[test]
fn phrase_filters_play_the_same_after_export() {
    let mut project = instrumented_project();
    write_phrase(&mut project, 0, 8, 6, &[0, 6, 7]);
    write_phrase(&mut project, 1, 16, 6, &[2, SFX_INSTRUMENT, 7]);
    write_phrase(&mut project, 2, 4, 6, &[WAVEFORM_INSTRUMENT, 1]);
    write_phrase(&mut project, 3, 16, 6, &[5, 3]);
    project
        .phrase_mut(PhraseId::new(0))
        .filters_mut()
        .set_reverb(2);
    let filters = project.phrase_mut(PhraseId::new(1)).filters_mut();
    filters.set_detune(1);
    filters.set_reverb(1);
    let filters = project.phrase_mut(PhraseId::new(2)).filters_mut();
    filters.set_detune(2);
    filters.set_reverb(2);
    let filters = project.phrase_mut(PhraseId::new(3)).filters_mut();
    filters.set_dampen(2);
    filters.set_noiz(true);
    filters.set_buzz(true);
    filters.set_detune(2);
    loop_from(&mut project, 2, 0);
    place_song_row(
        &mut project,
        0,
        &[
            [plays(0), plays(1), plays(2), plays(3)],
            [plays(3), plays(0), plays(1), plays(2)],
        ],
    );

    assert_exports_sample_for_sample(&project, 96 + 96);
}

#[test]
fn a_shorter_32_step_phrase_left_of_a_longer_one_plays_the_same_after_export() {
    let mut project = instrumented_project();
    write_phrase(&mut project, 0, 32, 3, &[0, 4]);
    write_phrase(&mut project, 1, 32, 5, &[2, 3]);
    project
        .phrase_mut(PhraseId::new(0))
        .filters_mut()
        .set_reverb(2);
    place_song_row(
        &mut project,
        0,
        &[
            [plays(0), plays(1), None, None],
            [plays(1), plays(0), None, None],
        ],
    );

    assert_exports_sample_for_sample(&project, 160 + 160);
}

#[test]
fn a_phrase_loop_longer_than_its_chain_row_is_cut_the_same_after_export() {
    let mut project = instrumented_project();
    write_phrase(&mut project, 0, 32, 8, &[0, 5]);
    write_phrase(&mut project, 1, 8, 6, &[2]);
    loop_from(&mut project, 0, 4);
    place_song_row(
        &mut project,
        0,
        &[
            [plays(0), plays(1), None, None],
            [plays(1), plays(0), None, None],
        ],
    );

    assert_exports_sample_for_sample(&project, 48 + 48);
}

#[test]
fn an_all_looping_chain_row_timed_by_the_rightmost_track_plays_the_same_after_export() {
    let mut project = instrumented_project();
    write_phrase(&mut project, 0, 8, 6, &[0, 3]);
    write_phrase(&mut project, 1, 16, 8, &[1]);
    loop_from(&mut project, 0, 0);
    loop_from(&mut project, 1, 3);
    place_song_row(&mut project, 0, &[[plays(0), plays(0), None, plays(1)]]);

    assert_exports_sample_for_sample(&project, 128);
}

#[test]
fn a_looping_song_plays_the_same_after_export() {
    let mut project = instrumented_project();
    write_phrase(&mut project, 0, 8, 6, &[0, SFX_INSTRUMENT]);
    write_phrase(&mut project, 1, 16, 6, &[2, 4]);
    write_phrase(&mut project, 2, 4, 6, &[WAVEFORM_INSTRUMENT]);
    loop_from(&mut project, 2, 0);
    place_song_row(&mut project, 0, &[[plays(1), None, None, None]]);
    place_song_row(
        &mut project,
        1,
        &[
            [plays(0), plays(1), None, None],
            [plays(2), plays(0), None, None],
        ],
    );
    mark(&mut project, 1, true, true, false);

    let song_row_0_ticks = 96;
    let song_row_1_ticks = 96 + 48;
    assert_exports_sample_for_sample(&project, song_row_0_ticks + 3 * song_row_1_ticks);
}

fn mark(project: &mut Project, row: usize, loop_start: bool, loop_back: bool, stop: bool) {
    let marks = SongRowMarks {
        loop_start,
        loop_back,
        stop,
    };
    project.set_song_row_marks(row, marks);
}

fn three_row_song() -> Project {
    let mut project = instrumented_project();
    write_phrase(&mut project, 0, 8, 6, &[0, SFX_INSTRUMENT]);
    write_phrase(&mut project, 1, 16, 6, &[2, 4]);
    write_phrase(&mut project, 2, 4, 6, &[WAVEFORM_INSTRUMENT]);
    loop_from(&mut project, 2, 0);
    place_song_row(&mut project, 0, &[[plays(1), None, None, None]]);
    place_song_row(
        &mut project,
        1,
        &[
            [plays(0), plays(1), None, None],
            [plays(2), plays(0), None, None],
        ],
    );
    place_song_row(&mut project, 2, &[[plays(0), None, plays(2), None]]);
    project
}

const THREE_ROW_TICKS: [usize; 3] = [96, 96 + 48, 48];

#[test]
fn a_loop_back_to_a_loop_start_plays_the_same_after_export() {
    let mut project = three_row_song();
    mark(&mut project, 1, true, false, false);
    mark(&mut project, 2, false, true, false);

    let [row_0, row_1, row_2] = THREE_ROW_TICKS;
    assert_exports_sample_for_sample(&project, row_0 + 3 * (row_1 + row_2));
}

#[test]
fn a_loop_back_with_no_loop_start_plays_the_same_after_export_from_pattern_0() {
    let mut project = three_row_song();
    mark(&mut project, 1, false, true, false);

    let [row_0, row_1, _] = THREE_ROW_TICKS;
    assert_exports_sample_for_sample_from(&project, 0, 3 * (row_0 + row_1));
}

#[test]
fn a_stop_plays_the_same_after_export() {
    let mut project = three_row_song();
    mark(&mut project, 1, true, false, true);
    mark(&mut project, 2, false, true, false);

    let [row_0, row_1, _] = THREE_ROW_TICKS;
    assert_exports_sample_for_sample(&project, row_0 + row_1);
}

#[test]
fn an_empty_song_row_ends_the_song_the_same_after_export() {
    let mut project = three_row_song();
    place_song_row(&mut project, 3, &[[plays(1), None, None, None]]);
    for track in 0..TRACKS {
        project.set_song_cell(2, track, None);
    }

    let [row_0, row_1, _] = THREE_ROW_TICKS;
    assert_exports_sample_for_sample(&project, row_0 + row_1);
}

#[test]
fn a_shorter_phrase_under_reverb_and_dampen_left_of_a_longer_one_plays_the_same_after_export() {
    let mut project = instrumented_project();
    write_phrase(&mut project, 0, 8, 6, &[0, 3]);
    write_phrase(&mut project, 1, 16, 6, &[2, 4]);
    let filters = project.phrase_mut(PhraseId::new(0)).filters_mut();
    filters.set_reverb(2);
    filters.set_dampen(2);
    place_song_row(&mut project, 0, &[[plays(0), plays(1), None, None]]);

    assert_exports_sample_for_sample(&project, 96);
}

fn write_silent_steps_on(project: &mut Project, id: u8, audible: &[u8], silent_instrument: u8) {
    write_phrase(project, id, 16, 6, audible);
    let phrase = project.phrase_mut(PhraseId::new(id));
    for index in (1..16).step_by(2) {
        *phrase.step_mut(index) = Step::new(30, silent_instrument, 0, 0).unwrap();
    }
    let filters = phrase.filters_mut();
    filters.set_detune(1);
    filters.set_reverb(1);
}

#[test]
fn silent_steps_on_custom_instruments_under_detune_and_reverb_play_the_same_after_export() {
    let mut project = instrumented_project();
    write_silent_steps_on(&mut project, 0, &[3, SFX_INSTRUMENT], SFX_INSTRUMENT);
    write_silent_steps_on(&mut project, 1, &[2], WAVEFORM_INSTRUMENT);
    write_silent_steps_on(&mut project, 2, &[4], 0x0E);
    place_song_row(&mut project, 0, &[[plays(0), plays(1), plays(2), None]]);

    assert_exports_sample_for_sample(&project, 96);
}

#[test]
fn a_whole_phrase_loop_that_sets_an_all_looping_chain_row_is_one_sfx_wherever_it_plays() {
    let mut project = instrumented_project();
    write_phrase(&mut project, 0, 32, 8, &[0, 3]);
    write_phrase(&mut project, 1, 8, 6, &[1]);
    write_phrase(&mut project, 2, 16, 8, &[2]);
    loop_from(&mut project, 0, 0);
    loop_from(&mut project, 1, 0);
    place_song_row(&mut project, 0, &[[plays(0), plays(1), None, None]]);
    place_song_row(&mut project, 1, &[[plays(0), plays(2), None, None]]);
    let claim = Claim {
        sfx: (0..8).chain(10..30).collect(),
        first_and_last_pattern: Some((FIRST_PATTERN, 30)),
    };
    let original = format!("{HEADER}__lua__\nprint(1)\n");

    let exported = export(&project, &claim, original.as_bytes()).unwrap();

    assert_eq!(exported.sfx_count, 3);
    assert_exports_sample_for_sample(&project, 256 + 128);
}

#[test]
fn a_whole_phrase_loop_beside_a_slower_loop_plays_the_same_after_export() {
    let mut project = instrumented_project();
    write_phrase(&mut project, 0, 32, 6, &[0, 3]);
    write_phrase(&mut project, 1, 4, 16, &[1]);
    loop_from(&mut project, 0, 0);
    loop_from(&mut project, 1, 0);
    place_song_row(&mut project, 0, &[[plays(0), plays(1), None, None]]);

    assert_exports_sample_for_sample(&project, 192);
}

#[test]
fn phrases_running_past_step_32_play_the_same_after_export() {
    let mut project = instrumented_project();
    write_phrase(&mut project, 0, 32, 4, &[0, 3]);
    write_phrase(&mut project, 1, 32, 4, &[2]);
    write_phrase(&mut project, 2, 32, 4, &[1, 5]);
    write_phrase(&mut project, 3, 8, 4, &[4]);
    write_phrase(&mut project, 4, 16, 4, &[SFX_INSTRUMENT]);
    project.phrase_mut(PhraseId::new(0)).set_loop(0, 40);
    project.phrase_mut(PhraseId::new(1)).set_loop(40, 0);
    project.phrase_mut(PhraseId::new(2)).set_loop(4, 40);
    loop_from(&mut project, 3, 0);
    project.phrase_mut(PhraseId::new(4)).set_loop(36, 40);
    write_phrase(&mut project, 5, 32, 4, &[3]);
    project.phrase_mut(PhraseId::new(5)).set_loop(36, 0);
    write_phrase(&mut project, 6, 32, 1, &[0]);
    project.phrase_mut(PhraseId::new(6)).set_loop(127, 0);
    write_phrase(&mut project, 7, 32, 2, &[2]);
    project.phrase_mut(PhraseId::new(7)).set_loop(127, 0);
    let timed_by_a_40_step_phrase = [plays(0), plays(1), None, None];
    let every_phrase_looping = [plays(3), plays(2), None, None];
    let a_loop_of_silent_steps = [plays(4), plays(1), plays(0), None];
    let a_shorter_phrase_past_32_left_of_the_longest = [plays(5), plays(1), None, None];
    let a_127_step_phrase_left_of_a_slower_one = [plays(6), plays(7), None, None];
    place_song_row(
        &mut project,
        0,
        &[
            timed_by_a_40_step_phrase,
            every_phrase_looping,
            a_loop_of_silent_steps,
            a_shorter_phrase_past_32_left_of_the_longest,
            a_127_step_phrase_left_of_a_slower_one,
        ],
    );

    assert_exports_sample_for_sample(&project, 160 * 4 + 254);
}

fn slide_to_volume_0(project: &mut Project, id: u8, step: usize, instrument: u8) {
    let phrase = project.phrase_mut(PhraseId::new(id));
    *phrase.step_mut(step) = Step::new(31, instrument, 0, SLIDE).unwrap();
}

#[test]
fn a_custom_instrument_only_a_slide_to_volume_0_plays_sounds_the_same_after_export() {
    let mut project = instrumented_project();
    write_phrase(&mut project, 0, 8, 6, &[0, 3]);
    write_phrase(&mut project, 1, 8, 6, &[2]);
    slide_to_volume_0(&mut project, 0, 1, SFX_INSTRUMENT);
    slide_to_volume_0(&mut project, 1, 3, WAVEFORM_INSTRUMENT);
    place_song_row(&mut project, 0, &[[plays(0), plays(1), None, None]]);

    assert_exports_sample_for_sample(&project, 48);
}

#[test]
fn a_slide_to_volume_0_heard_when_its_phrase_loop_repeats_sounds_the_same_after_export() {
    let mut project = instrumented_project();
    write_phrase(&mut project, 0, 3, 6, &[0, 3]);
    write_phrase(&mut project, 1, 16, 6, &[2]);
    slide_to_volume_0(&mut project, 0, 0, SFX_INSTRUMENT);
    loop_from(&mut project, 0, 0);
    place_song_row(&mut project, 0, &[[plays(0), plays(1), None, None]]);

    assert_exports_sample_for_sample(&project, 96);
}
