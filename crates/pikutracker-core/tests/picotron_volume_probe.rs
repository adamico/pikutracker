mod picotron_support;

use picotron_support::NODE_BYTES;
use picotron_support::probe_cart::{OSCILLATOR, ProbeCart, ROOT, built_in, probe_instrument};
use pikutracker_core::picotron_cart::{
    PicotronInstrument, PicotronPattern, PicotronRow, PicotronTrack, TRACK_ROWS,
};

const PROBE_CART_NAME: &str = "volume-probe.p64";
const TRIANGLE: u8 = 0;
const PHASER: u8 = 7;
const SECOND: usize = 2;
const PARENT_BYTE: usize = 0x00;
const VOLUME_BYTE: usize = 0x05;
const SPEED: u8 = 16;
const LOUD: u8 = 0x30;
const C3: u8 = 60;
const SILENT_ROWS: usize = 8;
const OSCILLATOR_VOLUMES: [u8; 10] = [0x30, 0x08, 0x10, 0x18, 0x20, 0x24, 0x28, 0x2C, 0x38, 0x40];
const ROW_VOLUMES: [u8; 8] = [0x30, 0x08, 0x10, 0x18, 0x20, 0x28, 0x38, 0x40];
const SECOND_VOLUMES: [u8; 6] = [0x18, 0x1C, 0x20, 0x24, 0x28, 0x30];

fn held(instrument: u8, pitch: u8, volume: u8) -> PicotronTrack {
    let mut track = PicotronTrack::new(SPEED);
    let (sounding, silent) = track.rows[..TRACK_ROWS].split_at_mut(TRACK_ROWS - SILENT_ROWS);
    sounding.fill(PicotronRow {
        pitch,
        instrument,
        volume,
        effect: 0,
        parameter: 0,
    });
    silent.fill(PicotronRow {
        volume: 0,
        ..PicotronRow::BLANK
    });
    track
}

fn with_volume(instrument: &PicotronInstrument, node: usize, volume: u8) -> PicotronInstrument {
    let mut edited = instrument.clone();
    edited.bytes_mut()[node * NODE_BYTES + VOLUME_BYTE] = volume;
    edited
}

fn volume_of(instrument: &PicotronInstrument, node: usize) -> u8 {
    instrument.bytes()[node * NODE_BYTES + VOLUME_BYTE]
}

fn parent_of(instrument: &PicotronInstrument, node: usize) -> u8 {
    instrument.bytes()[node * NODE_BYTES + PARENT_BYTE]
}

fn under_root(instrument: &PicotronInstrument, node: usize) -> PicotronInstrument {
    let mut edited = instrument.clone();
    edited.bytes_mut()[node * NODE_BYTES + PARENT_BYTE] = ROOT as u8;
    edited
}

struct Take {
    name: String,
    instrument: PicotronInstrument,
    pitch: u8,
    row_volume: u8,
}

fn takes() -> Vec<Take> {
    let triangle = built_in(TRIANGLE);
    let phaser = built_in(PHASER);
    let mut takes = Vec::new();
    for volume in OSCILLATOR_VOLUMES {
        takes.push(Take {
            name: format!("osc {volume:#04x}"),
            instrument: with_volume(&triangle, OSCILLATOR, volume),
            pitch: C3,
            row_volume: LOUD,
        });
    }
    for volume in ROW_VOLUMES {
        takes.push(Take {
            name: format!("row {volume:#04x}"),
            instrument: triangle.clone(),
            pitch: C3,
            row_volume: volume,
        });
    }
    for volume in SECOND_VOLUMES {
        takes.push(Take {
            name: format!("pair {volume:#04x}"),
            instrument: with_volume(&phaser, SECOND, volume),
            pitch: C3,
            row_volume: LOUD,
        });
    }
    takes.push(Take {
        name: "pair root 0x18".to_owned(),
        instrument: under_root(&with_volume(&phaser, SECOND, 0x18), SECOND),
        pitch: C3,
        row_volume: LOUD,
    });
    takes
}

fn probe() -> ProbeCart {
    let mut cart = ProbeCart::new();
    let takes = takes();
    for (index, take) in takes.iter().enumerate() {
        let slot = cart.instrument(&take.name, take.instrument.clone());
        let track = cart.track(&held(slot, take.pitch, take.row_volume));
        let last = index + 1 == takes.len();
        let flow = if last { PicotronPattern::STOP } else { 0 };
        let pattern = cart.pattern_flowing(&[track], flow);
        cart.entry(&take.name, &[slot], &[track], pattern);
    }
    cart
}

#[test]
fn each_oscillator_take_changes_only_the_triangles_oscillator_volume() {
    let cart = probe().cart();
    let mut triangle = built_in(TRIANGLE);
    triangle.set_name("");

    for volume in OSCILLATOR_VOLUMES {
        let name = format!("osc {volume:#04x}");
        let mut instrument = probe_instrument(&cart, &name);
        assert_eq!(volume_of(&instrument, OSCILLATOR), volume, "{name}");
        instrument.set_name("");
        assert_eq!(
            with_volume(&instrument, OSCILLATOR, LOUD).bytes(),
            triangle.bytes(),
            "{name}"
        );
    }
}

#[test]
fn each_pair_take_changes_only_the_phasers_second_oscillator_volume() {
    let cart = probe().cart();
    let mut phaser = built_in(PHASER);
    phaser.set_name("");
    let exported = volume_of(&phaser, SECOND);

    for volume in SECOND_VOLUMES {
        let name = format!("pair {volume:#04x}");
        let mut instrument = probe_instrument(&cart, &name);
        assert_eq!(volume_of(&instrument, SECOND), volume, "{name}");
        instrument.set_name("");
        assert_eq!(
            with_volume(&instrument, SECOND, exported).bytes(),
            phaser.bytes(),
            "{name}"
        );
    }
}

#[test]
fn the_root_pair_hangs_its_second_oscillator_under_the_root() {
    let cart = probe().cart();
    let instrument = probe_instrument(&cart, "pair root 0x18");

    assert_eq!(parent_of(&built_in(PHASER), SECOND), OSCILLATOR as u8);
    assert_eq!(parent_of(&instrument, SECOND), ROOT as u8);
    assert_eq!(volume_of(&instrument, SECOND), 0x18);
}

#[test]
fn every_probe_track_plays_a_probe_instrument_or_a_built_in_one() {
    probe().assert_every_track_plays_a_named_instrument();
}

#[test]
#[ignore = "writes the volume probe Picotron Cart into PROBE_DIR"]
fn write_the_volume_probe_cart() {
    probe().write_into_probe_dir(PROBE_CART_NAME);
}
