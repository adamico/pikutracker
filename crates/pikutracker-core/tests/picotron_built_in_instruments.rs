mod picotron_support;

use picotron_support::{
    KIND_BYTE, MUSIC_FILE, PARENT_BYTE, exported, music_image, nodes, note,
    picotrons_blank_music_image, project_playing,
};
use pikutracker_core::picotron_cart::{MusicImage, PicotronInstrument};

const VOLUME_BYTE: usize = 0x05;
const TUNE_BYTE: usize = 0x0D;
const BEND_BYTE: usize = 0x11;
const WAVE_POSITION_BYTE: usize = 0x15;
const BYTE_0X18: usize = 0x18;
const KIND_MASK: u8 = 0x0F;
const WAVETABLE_SHIFT: u8 = 4;
const WAVETABLE_DESCRIPTORS: std::ops::Range<usize> = 0x1E0..0x1E8;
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
fn every_built_in_instrument_reads_the_wavetables_picotron_gives_a_new_instrument() {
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
fn the_five_plain_shapes_sit_at_evenly_spaced_wave_positions_of_the_default_wavetable() {
    let image = exported_image();

    let positions: Vec<u8> = (0..5)
        .map(|slot| {
            let oscillators = oscillators(&image.instrument(slot));
            assert_eq!(oscillators.len(), 1, "slot {slot}");
            assert_eq!(wavetable(&oscillators[0]), 0, "slot {slot}");
            oscillators[0][WAVE_POSITION_BYTE]
        })
        .collect();

    let steps: Vec<u8> = positions.windows(2).map(|pair| pair[1] - pair[0]).collect();
    assert!(steps.iter().all(|&step| step > 0 && step == steps[0]));
}

#[test]
fn organ_is_two_triangles_an_octave_apart() {
    let organ = instrument(5);
    let triangle = &oscillators(&instrument(0))[0];

    let oscillators = oscillators(&organ);

    assert_eq!(oscillators.len(), 2);
    for oscillator in &oscillators {
        assert_eq!(oscillator[WAVE_POSITION_BYTE], triangle[WAVE_POSITION_BYTE]);
    }
    assert_eq!(oscillators[0][TUNE_BYTE], 0);
    assert_eq!(oscillators[1][TUNE_BYTE], 12);
}

#[test]
fn phaser_is_two_triangles_at_volumes_2_to_1_the_second_detuned_by_13_6_cents() {
    let phaser = instrument(7);
    let triangle = &oscillators(&instrument(0))[0];

    let oscillators = oscillators(&phaser);

    assert_eq!(oscillators.len(), 2);
    for oscillator in &oscillators {
        assert_eq!(oscillator[WAVE_POSITION_BYTE], triangle[WAVE_POSITION_BYTE]);
    }
    assert_eq!(oscillators[0][VOLUME_BYTE], 2 * oscillators[1][VOLUME_BYTE]);
    assert_eq!(oscillators[0][BEND_BYTE], 0);
    let bend_steps_per_semitone = 256.0;
    let expected = (-13.6_f64 / 100.0 * bend_steps_per_semitone).round() as i8;
    assert_eq!(oscillators[1][BEND_BYTE] as i8, expected);
}

#[test]
fn noise_reads_picotrons_noise_wavetable_through_a_filter() {
    let noise = instrument(6);

    let nodes = nodes(&noise);
    let oscillators: Vec<usize> = (0..nodes.len())
        .filter(|&index| kind(&nodes[index]) == OSCILLATOR_KIND)
        .collect();
    let filters: Vec<&Vec<u8>> = nodes
        .iter()
        .filter(|node| kind(node) == FILTER_KIND)
        .collect();

    assert_eq!(oscillators.len(), 1);
    assert_eq!(wavetable(&nodes[oscillators[0]]), 1);
    assert_eq!(nodes[oscillators[0]][BYTE_0X18], 0);
    assert_eq!(filters.len(), 1);
    assert_eq!(usize::from(filters[0][PARENT_BYTE]), oscillators[0]);
}
