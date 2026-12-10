mod picotron_support;

use picotron_support::NODE_BYTES;
use picotron_support::probe_cart::{ProbeCart, built_in, probe_instrument};
use pikutracker_core::picotron_cart::{
    PicotronInstrument, PicotronPattern, PicotronRow, PicotronTrack, TRACK_ROWS,
};

const PROBE_CART_NAME: &str = "phaser-bend-probe.p64";
const PHASER: u8 = 7;
const SECOND: usize = 2;
const BEND_BYTE: usize = 0x11;
const EXPORTED_BEND: i8 = -34;
const SPEED: u8 = 32;
const LOUD: u8 = 0x30;
const PICO8_C0: u8 = 24;
const PICO8_C1: u8 = 36;
const PICO8_C2: u8 = 48;
const PICO8_C3: u8 = 60;
const OTHER_BENDS: [(&str, i8); 2] = [("half", -17), ("double", -70)];
const SILENT_ROWS: usize = 4;

fn held(instrument: u8, pitch: u8) -> PicotronTrack {
    let mut track = PicotronTrack::new(SPEED);
    let (sounding, silent) = track.rows[..TRACK_ROWS].split_at_mut(TRACK_ROWS - SILENT_ROWS);
    sounding.fill(PicotronRow {
        pitch,
        instrument,
        volume: LOUD,
        effect: 0,
        parameter: 0,
    });
    silent.fill(PicotronRow {
        volume: 0,
        ..PicotronRow::BLANK
    });
    track
}

fn bent(bend: i8) -> PicotronInstrument {
    let mut phaser = built_in(PHASER);
    phaser.bytes_mut()[SECOND * NODE_BYTES + BEND_BYTE] = bend as u8;
    phaser
}

fn second_bend(instrument: &PicotronInstrument) -> i8 {
    instrument.bytes()[SECOND * NODE_BYTES + BEND_BYTE] as i8
}

impl ProbeCart {
    fn held_alone(&mut self, name: &str, instrument: u8, pitch: u8, flow: u8) {
        let track = self.track(&held(instrument, pitch));
        let pattern = self.pattern_flowing(&[track], flow);
        self.entry(name, &[instrument], &[track], pattern);
    }
}

fn probe() -> ProbeCart {
    let mut cart = ProbeCart::new();
    for (name, pitch) in [
        ("p1 export c-0", PICO8_C0),
        ("p2 export c-1", PICO8_C1),
        ("p3 export c-2", PICO8_C2),
        ("p4 export c-3", PICO8_C3),
    ] {
        cart.held_alone(name, PHASER, pitch, 0);
    }
    for (index, (label, bend)) in OTHER_BENDS.into_iter().enumerate() {
        let name = format!("p{} {label} c-1", index + 5);
        let slot = cart.instrument(&name, bent(bend));
        let last = index + 1 == OTHER_BENDS.len();
        let flow = if last { PicotronPattern::STOP } else { 0 };
        cart.held_alone(&name, slot, PICO8_C1, flow);
    }
    cart
}

#[test]
fn the_exported_phaser_entries_play_the_built_in_phaser_bent_as_export_writes_it() {
    assert_eq!(second_bend(&built_in(PHASER)), EXPORTED_BEND);
}

#[test]
fn each_other_bend_entry_bends_only_the_phasers_second_oscillator() {
    let cart = probe().cart();
    let phaser = built_in(PHASER);

    for (index, (label, bend)) in OTHER_BENDS.into_iter().enumerate() {
        let name = format!("p{} {label} c-1", index + 5);
        let instrument = probe_instrument(&cart, &name);
        assert_eq!(second_bend(&instrument), bend, "{name}");
        let mut unbent = instrument.clone();
        unbent.bytes_mut()[SECOND * NODE_BYTES + BEND_BYTE] = EXPORTED_BEND as u8;
        unbent.set_name("");
        let mut reference = phaser.clone();
        reference.set_name("");
        assert_eq!(unbent.bytes(), reference.bytes(), "{name}");
    }
}

#[test]
fn every_probe_track_plays_a_probe_instrument_or_a_built_in_one() {
    probe().assert_every_track_plays_a_named_instrument();
}

#[test]
#[ignore = "writes the phaser bend probe Picotron Cart into PROBE_DIR"]
fn write_the_phaser_bend_probe_cart() {
    probe().write_into_probe_dir(PROBE_CART_NAME);
}
