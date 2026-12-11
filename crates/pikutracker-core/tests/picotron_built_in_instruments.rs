mod picotron_support;

use picotron_support::probe_cart::OSCILLATOR;
use picotron_support::{
    KIND_BYTE, MUSIC_FILE, PARENT_BYTE, PARENT_VOLUME_FULL_SCALE, exported, music_image, nodes,
    note, picotrons_blank_music_image, project_playing,
};
use pikutracker_core::picotron_cart::{MusicImage, PicotronInstrument};

const VOLUME_BYTE: usize = 0x05;
const BEND_BYTE: usize = 0x11;
const WAVE_POSITION_BYTE: usize = 0x15;
const KIND_MASK: u8 = 0x0F;
const WAVETABLE_SHIFT: u8 = 4;
const WAVETABLE_DESCRIPTORS: std::ops::Range<usize> = 0x1E0..0x1E8;
const DESCRIPTOR_BYTES: usize = 4;
const EXACT_WAVETABLE: u8 = 2;
const LOADED_AT: usize = 0x30000;
const TABLES: std::ops::Range<usize> = 0x8000..0x10000;
const SAMPLES: usize = 1024;
const SHAPE_SIZE_LOG2: u8 = 10;
const NOISE_SAMPLES: usize = 8192;
const NOISE_SIZE_LOG2: u8 = 13;
const TUNE_BYTE: usize = 0x0D;
const FULL_SCALE: i16 = i16::MAX;
const ONE_ENTRY: u8 = 0;
const OSCILLATOR_KIND: u8 = 0x02;
const FILTER_KIND: u8 = 0x08;

fn exported_image() -> MusicImage {
    let project = project_playing(&[(0, &[note(12, 2, 5)])], &[[Some(0), None, None, None]]);
    music_image(&exported(project), MUSIC_FILE)
}

fn instrument(slot: usize) -> PicotronInstrument {
    exported_image().instrument(slot)
}

fn kind(node: &[u8]) -> u8 {
    node[KIND_BYTE] & KIND_MASK
}

fn wavetable(node: &[u8]) -> u8 {
    node[KIND_BYTE] >> WAVETABLE_SHIFT
}

fn oscillators(instrument: &PicotronInstrument) -> Vec<Vec<u8>> {
    nodes(instrument)
        .into_iter()
        .filter(|node| kind(node) == OSCILLATOR_KIND)
        .collect()
}

#[test]
fn slots_0_to_7_hold_the_built_in_instruments_by_name() {
    let image = exported_image();

    let names: Vec<String> = (0..8).map(|slot| image.instrument(slot).name()).collect();

    assert_eq!(
        names,
        [
            "triangle",
            "tilted saw",
            "saw",
            "square",
            "pulse",
            "organ",
            "noise",
            "phaser"
        ]
    );
}

#[test]
fn every_built_in_instrument_keeps_the_default_and_noise_wavetables_picotron_gives_a_new_instrument()
 {
    let image = exported_image();
    let default = picotrons_blank_music_image().instrument(0);

    for slot in 0..8 {
        assert_eq!(
            image.instrument(slot).bytes()[WAVETABLE_DESCRIPTORS],
            default.bytes()[WAVETABLE_DESCRIPTORS],
            "slot {slot}"
        );
    }
}

#[test]
fn phaser_is_two_exact_triangles_the_second_under_the_first_heard_at_half_and_bent_to_pico8s_127_to_128()
 {
    let phaser = instrument(7);

    let oscillators = oscillators(&phaser);

    assert_eq!(oscillators.len(), 2);
    for oscillator in &oscillators {
        assert_eq!(wavetable(oscillator), EXACT_WAVETABLE);
        assert_eq!(oscillator[WAVE_POSITION_BYTE], 0);
    }
    assert_eq!(exact_table(7), exact_table(0));
    assert_eq!(oscillators[0][VOLUME_BYTE], 0x30);
    assert_eq!(usize::from(oscillators[1][PARENT_BYTE]), OSCILLATOR);
    let heard_against_its_parent =
        f64::from(oscillators[1][VOLUME_BYTE]) / f64::from(PARENT_VOLUME_FULL_SCALE);
    assert_eq!(heard_against_its_parent, 0.5);
    assert_eq!(oscillators[0][BEND_BYTE], 0);
    let bend_steps_per_semitone = 248.0;
    let semitones = 12.0 * (127.0_f64 / 128.0).log2();
    let expected = (semitones * bend_steps_per_semitone).round() as i8;
    assert_eq!(expected, -34);
    assert_eq!(oscillators[1][BEND_BYTE] as i8, expected);
}

fn noise_table() -> Vec<i16> {
    table(6, NOISE_SIZE_LOG2, NOISE_SAMPLES)
}

fn rms(table: &[i16]) -> f64 {
    let squares: f64 = table.iter().map(|&sample| f64::from(sample).powi(2)).sum();
    (squares / table.len() as f64).sqrt()
}

#[test]
fn noise_plays_one_oscillator_six_octaves_down_on_its_own_table_with_no_filter() {
    plays_one_exact_oscillator(6);
    let noise = instrument(6);

    let nodes = nodes(&noise);

    assert_eq!(oscillators(&noise)[0][TUNE_BYTE] as i8, -72);
    assert!(nodes.iter().all(|node| kind(node) != FILTER_KIND));
    assert_eq!(noise_table().len(), NOISE_SAMPLES);
}

#[test]
fn noise_is_as_loud_against_the_triangle_as_pico8s_noise_at_c4() {
    let pico8_noise_against_triangle_at_c4 = 7428.0 / 6644.0;

    let ratio = rms(&noise_table()) / rms(&exact_table(0));

    assert!(
        (ratio / pico8_noise_against_triangle_at_c4 - 1.0).abs() < 0.03,
        "ratio {ratio}"
    );
}

#[test]
fn noise_is_pico8s_noise_smoothed_as_picotron_reads_it_six_octaves_down() {
    let table = noise_table();
    let mean_product: f64 = table
        .windows(2)
        .map(|pair| f64::from(pair[0]) * f64::from(pair[1]))
        .sum::<f64>()
        / (table.len() - 1) as f64;

    let correlation = mean_product / rms(&table).powi(2);

    let note_cycles_per_sample = 1.0 / 16.0;
    let expected = 1.0 / (1.0 + note_cycles_per_sample * 8.858_923);
    assert!(
        (correlation - expected).abs() < 0.03,
        "correlation {correlation}"
    );
}

#[test]
fn the_noise_table_does_not_overlap_the_fixed_shapes() {
    let noise = exact_table_offset(6);

    for slot in 0..6 {
        let shape = exact_table_offset(slot);
        assert!(
            shape + SAMPLES * 2 <= noise || noise + NOISE_SAMPLES * 2 <= shape,
            "slot {slot}"
        );
    }
}

fn exact_table(slot: usize) -> Vec<i16> {
    table(slot, SHAPE_SIZE_LOG2, SAMPLES)
}

fn table(slot: usize, size_log2: u8, samples: usize) -> Vec<i16> {
    let image = exported_image();
    let instrument = image.instrument(slot);
    let at = WAVETABLE_DESCRIPTORS.start + usize::from(EXACT_WAVETABLE) * DESCRIPTOR_BYTES;
    let descriptor = &instrument.bytes()[at..at + DESCRIPTOR_BYTES];
    let address = (usize::from(descriptor[0]) << 8) | (usize::from(descriptor[1]) << 16);
    assert_eq!(descriptor[2], size_log2, "slot {slot}");
    assert_eq!(descriptor[3], ONE_ENTRY, "slot {slot}");
    let offset = address - LOADED_AT;
    assert!(
        TABLES.contains(&offset),
        "slot {slot}: table at {offset:#x}"
    );
    assert!(offset + samples * 2 <= TABLES.end, "slot {slot}");
    image.bytes()[offset..offset + samples * 2]
        .chunks(2)
        .map(|pair| i16::from_le_bytes([pair[0], pair[1]]))
        .collect()
}

#[test]
fn triangle_plays_pico8s_triangle_from_its_own_table_in_the_music_file() {
    plays_one_exact_oscillator(0);

    let table = exact_table(0);

    assert_eq!(table[0], -FULL_SCALE);
    assert_eq!(table[SAMPLES / 2], FULL_SCALE);
    assert_eq!(table[SAMPLES / 4], 0);
    for i in 1..SAMPLES {
        assert_eq!(table[i], table[SAMPLES - i], "sample {i}");
    }
}

fn of_full_scale(fraction: f32) -> i16 {
    (f32::from(FULL_SCALE) * fraction).round() as i16
}

fn exact_table_offset(slot: usize) -> usize {
    let instrument = instrument(slot);
    let at = WAVETABLE_DESCRIPTORS.start + usize::from(EXACT_WAVETABLE) * DESCRIPTOR_BYTES;
    let descriptor = &instrument.bytes()[at..at + DESCRIPTOR_BYTES];
    ((usize::from(descriptor[0]) << 8) | (usize::from(descriptor[1]) << 16)) - LOADED_AT
}

#[test]
fn the_six_fixed_shapes_have_tables_that_do_not_overlap() {
    let mut offsets: Vec<usize> = (0..6).map(exact_table_offset).collect();
    offsets.sort_unstable();

    assert!(
        offsets
            .windows(2)
            .all(|pair| pair[1] - pair[0] >= SAMPLES * 2)
    );
}

fn plays_one_exact_oscillator(slot: usize) {
    let oscillators = oscillators(&instrument(slot));
    assert_eq!(oscillators.len(), 1, "slot {slot}");
    assert_eq!(wavetable(&oscillators[0]), EXACT_WAVETABLE, "slot {slot}");
    assert_eq!(oscillators[0][WAVE_POSITION_BYTE], 0, "slot {slot}");
}

fn drops(table: &[i16]) -> Vec<usize> {
    (1..table.len())
        .filter(|&i| table[i] < table[i - 1])
        .collect()
}

#[test]
fn tilted_saw_rises_for_seven_eighths_of_its_cycle_then_falls() {
    plays_one_exact_oscillator(1);

    let table = exact_table(1);

    assert_eq!(
        drops(&table),
        (SAMPLES * 7 / 8 + 1..SAMPLES).collect::<Vec<_>>()
    );
    assert_eq!(table[SAMPLES * 7 / 8], FULL_SCALE);
    assert_eq!(table[0], -FULL_SCALE);
}

#[test]
fn saw_rises_through_its_whole_cycle_from_minus_to_plus_two_thirds_of_full_scale() {
    plays_one_exact_oscillator(2);

    let table = exact_table(2);

    let two_thirds = of_full_scale(2.0 / 3.0);
    assert!(drops(&table).is_empty());
    assert_eq!(table[0], -two_thirds);
    assert_eq!(table[SAMPLES / 2], 0);
    assert!(table[SAMPLES - 1] < two_thirds && table[SAMPLES - 1] > two_thirds - 50);
}

fn high_samples(table: &[i16]) -> Vec<usize> {
    (0..table.len()).filter(|&i| table[i] > 0).collect()
}

#[test]
fn square_is_high_for_the_second_half_of_its_cycle_at_half_full_scale() {
    plays_one_exact_oscillator(3);

    let table = exact_table(3);

    assert_eq!(
        high_samples(&table),
        (SAMPLES / 2..SAMPLES).collect::<Vec<_>>()
    );
    assert!(
        table
            .iter()
            .all(|&sample| sample.abs() == of_full_scale(0.5))
    );
}

#[test]
fn pulse_is_high_for_the_last_5_16ths_of_its_cycle_at_half_full_scale() {
    plays_one_exact_oscillator(4);

    let table = exact_table(4);

    assert_eq!(
        high_samples(&table),
        (SAMPLES * 11 / 16..SAMPLES).collect::<Vec<_>>()
    );
    assert!(
        table
            .iter()
            .all(|&sample| sample.abs() == of_full_scale(0.5))
    );
}

#[test]
fn organ_is_one_oscillator_whose_cycle_has_a_tall_bump_then_a_short_one() {
    plays_one_exact_oscillator(5);

    let table = exact_table(5);

    let peaks: Vec<(usize, i16)> = (1..SAMPLES - 1)
        .filter(|&i| table[i] > table[i - 1] && table[i] >= table[i + 1])
        .map(|i| (i, table[i]))
        .collect();
    let two_thirds = (f32::from(FULL_SCALE) * 2.0 / 3.0).round() as i16;
    let two_ninths = (f32::from(FULL_SCALE) * 2.0 / 9.0).round() as i16;
    assert_eq!(
        peaks,
        [(SAMPLES / 4, two_thirds), (SAMPLES * 3 / 4, two_ninths)]
    );
}
