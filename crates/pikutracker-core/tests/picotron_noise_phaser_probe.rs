mod picotron_support;

use picotron_support::envelope_playback::{played_tables, played_ticks};
use picotron_support::{MUSIC_FILE, exported, music_image, note, project_playing};
use pikutracker_core::picotron_cart::{
    INSTRUMENT_BYTES, MusicImage, PATTERN_CHANNELS, PicotronCart, PicotronEnvelope,
    PicotronInstrument, PicotronKnob, PicotronParameter, PicotronPattern, PicotronRow,
    PicotronTrack, Section, TRACK_ROWS,
};
use pikutracker_core::picotron_export::{BUILT_IN_INSTRUMENTS, built_in_instrument};
use std::path::PathBuf;

const PROBE_MUSIC_FILE: &str = "sfx/0.sfx";
const PROBE_CART_NAME: &str = "noise-phaser-probe.p64";
const MUSIC_FILE_METADATA: &str = "pod";
const INSTRUMENT_SLOTS: usize = 64;
const FIRST_PROBE_INSTRUMENT: u8 = 8;
const ROOT: usize = 0;
const OSCILLATOR: usize = 1;
const SECOND: usize = 2;
const THIRD: usize = 3;
const TRIANGLE: u8 = 0;
const NOISE: u8 = 6;
const PHASER: u8 = 7;
const NODE_BYTES: usize = 0x20;
const PARENT_BYTE: usize = 0x00;
const KIND_BYTE: usize = 0x01;
const VOLUME_BYTE: usize = 0x05;
const TUNE_BYTE: usize = 0x0D;
const OSCILLATOR_KIND: u8 = 0x02;
const WAVETABLE_SHIFT: u8 = 4;
const DESCRIPTORS_AT: usize = 0x1E0;
const DESCRIPTOR_BYTES: usize = 4;
const EXACT_WAVETABLE: usize = 2;
const SPEED: u8 = 16;
const LOUD: u8 = 0x30;
const HALF: u8 = 0x18;
const LOUDEST: u8 = 0x40;
const C4: u8 = 48;
const E4: u8 = 52;
const G4: u8 = 55;
const MAJOR_THIRD: i8 = 4;
const FIFTH: i8 = 7;
const FULL_TUNE_FROM: u8 = 0x80;
const FULL_TUNE_TO: u8 = 0x7F;
const MAJOR_CHORD: [i8; 4] = [0, 4, 7, 12];
const ON_OFF: [u8; 2] = [255, 0];
const OFF_ON: [u8; 2] = [0, 255];
const LOUD_THEN_LOUDEST: [u8; 2] = [191, 255];

struct ProbeEntry {
    name: String,
    tracks: Vec<usize>,
    pattern: usize,
}

struct ProbeCart {
    image: MusicImage,
    next_instrument: u8,
    next_track: usize,
    next_pattern: usize,
    entries: Vec<ProbeEntry>,
}

impl ProbeCart {
    fn new() -> Self {
        let project = project_playing(&[(0, &[note(24, 0, 5)])], &[[Some(0), None, None, None]]);
        Self {
            image: music_image(&exported(project), MUSIC_FILE),
            next_instrument: FIRST_PROBE_INSTRUMENT,
            next_track: 0,
            next_pattern: 0,
            entries: Vec::new(),
        }
    }

    fn instrument(&mut self, name: &str, mut instrument: PicotronInstrument) -> u8 {
        let slot = self.next_instrument;
        instrument.set_name(name);
        self.image.set_instrument(usize::from(slot), &instrument);
        self.next_instrument += 1;
        slot
    }

    fn track(&mut self, track: &PicotronTrack) -> usize {
        let index = self.next_track;
        self.image.set_track(index, track);
        self.next_track += 1;
        index
    }

    fn played(&mut self, name: &str, probe: &PicotronTrack, references: &[PicotronTrack]) {
        let tracks: Vec<usize> = std::iter::once(probe)
            .chain(references)
            .map(|track| self.track(track))
            .collect();
        let channels: [u8; PATTERN_CHANNELS] =
            std::array::from_fn(|channel| tracks.get(channel).map_or(0, |&track| track as u8));
        let mask = (1u8 << tracks.len()) - 1;
        let pattern = self.next_pattern;
        self.image
            .set_pattern(pattern, PicotronPattern::new(channels, 0, mask));
        self.next_pattern += 1;
        self.entries.push(ProbeEntry {
            name: name.to_owned(),
            tracks,
            pattern,
        });
    }

    fn against(
        &mut self,
        name: &str,
        instrument: PicotronInstrument,
        references: &[PicotronTrack],
    ) {
        let slot = self.instrument(name, instrument);
        self.played(name, &held(slot, C4), references);
    }

    fn cart(&self) -> Vec<u8> {
        let mut cart = PicotronCart::read(&picotron_support::new_picotron_cart()).unwrap();
        cart.set_section(Section::binary(
            PROBE_MUSIC_FILE,
            &self.image.to_music_file(MUSIC_FILE_METADATA),
        ));
        cart.write()
    }
}

fn loud(pitch: u8, instrument: u8) -> PicotronRow {
    at(pitch, instrument, LOUD)
}

fn at(pitch: u8, instrument: u8, volume: u8) -> PicotronRow {
    PicotronRow {
        pitch,
        instrument,
        volume,
        effect: 0,
        parameter: 0,
    }
}

fn silent() -> PicotronRow {
    PicotronRow {
        volume: 0,
        ..PicotronRow::BLANK
    }
}

fn every_row(row: impl Fn(usize) -> PicotronRow) -> PicotronTrack {
    let mut track = PicotronTrack::new(SPEED);
    for (index, slot) in track.rows.iter_mut().enumerate() {
        *slot = row(index);
    }
    track
}

fn held(instrument: u8, pitch: u8) -> PicotronTrack {
    every_row(|_| loud(pitch, instrument))
}

fn alternating(first: PicotronRow, second: PicotronRow) -> PicotronTrack {
    every_row(|index| {
        if index.is_multiple_of(2) {
            first
        } else {
            second
        }
    })
}

fn on_and_off(instrument: u8, pitch: u8, volume: u8) -> PicotronTrack {
    alternating(at(pitch, instrument, volume), silent())
}

fn stepping(instrument: u8, from: u8, semitones: &[i8]) -> PicotronTrack {
    every_row(|index| {
        loud(
            from.wrapping_add_signed(semitones[index % semitones.len()]),
            instrument,
        )
    })
}

fn built_in(slot: u8) -> PicotronInstrument {
    built_in_instrument(&BUILT_IN_INSTRUMENTS[usize::from(slot)])
}

fn edited(
    instrument: &PicotronInstrument,
    edit: impl FnOnce(&mut [u8; INSTRUMENT_BYTES]),
) -> PicotronInstrument {
    let mut bytes: [u8; INSTRUMENT_BYTES] = instrument.bytes().try_into().unwrap();
    edit(&mut bytes);
    PicotronInstrument::new(bytes)
}

fn node_at(bytes: &mut [u8; INSTRUMENT_BYTES], node: usize) -> &mut [u8] {
    &mut bytes[node * NODE_BYTES..(node + 1) * NODE_BYTES]
}

fn oscillator_of(instrument: &PicotronInstrument) -> [u8; NODE_BYTES] {
    instrument.bytes()[OSCILLATOR * NODE_BYTES..(OSCILLATOR + 1) * NODE_BYTES]
        .try_into()
        .unwrap()
}

fn descriptor_at(wavetable: usize) -> std::ops::Range<usize> {
    let at = DESCRIPTORS_AT + wavetable * DESCRIPTOR_BYTES;
    at..at + DESCRIPTOR_BYTES
}

fn exact_descriptor_of(instrument: &PicotronInstrument) -> [u8; DESCRIPTOR_BYTES] {
    instrument.bytes()[descriptor_at(EXACT_WAVETABLE)]
        .try_into()
        .unwrap()
}

fn with_oscillator(
    instrument: &PicotronInstrument,
    node: usize,
    oscillator: [u8; NODE_BYTES],
    parent: usize,
) -> PicotronInstrument {
    edited(instrument, |bytes| {
        let written = node_at(bytes, node);
        written.copy_from_slice(&oscillator);
        written[PARENT_BYTE] = parent as u8;
    })
}

fn under(instrument: &PicotronInstrument, node: usize, parent: usize) -> PicotronInstrument {
    edited(instrument, |bytes| {
        node_at(bytes, node)[PARENT_BYTE] = parent as u8;
    })
}

fn tuned(instrument: &PicotronInstrument, node: usize, semitones: i8) -> PicotronInstrument {
    edited(instrument, |bytes| {
        node_at(bytes, node)[TUNE_BYTE] = semitones as u8;
    })
}

fn at_volume(instrument: &PicotronInstrument, node: usize, volume: u8) -> PicotronInstrument {
    edited(instrument, |bytes| {
        node_at(bytes, node)[VOLUME_BYTE] = volume;
    })
}

fn with_descriptor(
    instrument: &PicotronInstrument,
    wavetable: usize,
    descriptor: [u8; DESCRIPTOR_BYTES],
) -> PicotronInstrument {
    edited(instrument, |bytes| {
        bytes[descriptor_at(wavetable)].copy_from_slice(&descriptor);
    })
}

fn on_wavetable(
    instrument: &PicotronInstrument,
    node: usize,
    wavetable: usize,
    descriptor: [u8; DESCRIPTOR_BYTES],
) -> PicotronInstrument {
    edited(
        &with_descriptor(instrument, wavetable, descriptor),
        |bytes| {
            node_at(bytes, node)[KIND_BYTE] =
                OSCILLATOR_KIND | (wavetable as u8) << WAVETABLE_SHIFT;
        },
    )
}

fn looping(leading: &[u8]) -> PicotronEnvelope {
    PicotronEnvelope {
        loop_start: 0,
        loop_end: leading.len() as u8,
        ..PicotronEnvelope::data(
            std::array::from_fn(|index| leading.get(index).copied().unwrap_or(0)),
            SPEED,
        )
    }
}

fn on_envelope(flags: u8, range_start: u8, value: u8, envelope: usize) -> PicotronParameter {
    PicotronParameter {
        flags: flags | PicotronParameter::OBSERVES_ENVELOPE,
        value,
        range_start,
        envelope_index: envelope as u8,
        scale: 0,
    }
}

fn tune_stepping(
    instrument: &PicotronInstrument,
    nodes: &[usize],
    envelope: usize,
    semitones: &[i8],
) -> PicotronInstrument {
    let mut instrument = instrument.clone();
    for &node in nodes {
        instrument.set_parameter(
            node,
            PicotronKnob::Tune,
            on_envelope(
                PicotronParameter::ADD | PicotronParameter::QUANTIZED,
                FULL_TUNE_FROM,
                FULL_TUNE_TO,
                envelope,
            ),
        );
    }
    let levels: Vec<u8> = semitones
        .iter()
        .map(|&offset| (i16::from(offset) + 128) as u8)
        .collect();
    instrument.set_envelope(envelope, &looping(&levels));
    instrument
}

fn gated(
    instrument: &PicotronInstrument,
    gates: &[(usize, u8)],
    envelope: usize,
    levels: &[u8],
) -> PicotronInstrument {
    let mut instrument = instrument.clone();
    for &(node, full) in gates {
        instrument.set_parameter(
            node,
            PicotronKnob::Vol,
            on_envelope(PicotronParameter::MULTIPLY, 0, full, envelope),
        );
    }
    instrument.set_envelope(envelope, &looping(levels));
    instrument
}

fn shared_envelopes(cart: &mut ProbeCart) {
    let triangle = built_in(TRIANGLE);
    let two_triangles = with_oscillator(&triangle, SECOND, oscillator_of(&triangle), ROOT);
    cart.against(
        "n1a shared tune",
        tune_stepping(
            &at_volume(&two_triangles, SECOND, HALF),
            &[OSCILLATOR, SECOND],
            1,
            &MAJOR_CHORD,
        ),
        &[stepping(TRIANGLE, C4, &MAJOR_CHORD)],
    );
    cart.against(
        "n1b shared vol",
        gated(
            &tuned(&two_triangles, SECOND, FIFTH),
            &[(OSCILLATOR, LOUD), (SECOND, HALF)],
            1,
            &ON_OFF,
        ),
        &[
            on_and_off(TRIANGLE, C4, LOUD),
            on_and_off(TRIANGLE, G4, HALF),
        ],
    );
}

fn second_wavetables(cart: &mut ProbeCart) {
    let triangle = built_in(TRIANGLE);
    let noise = built_in(NOISE);
    let noise_descriptor = exact_descriptor_of(&noise);
    for (name, wavetable) in [("n2a noise wt3", 3), ("n2b noise wt1", 1)] {
        cart.against(
            name,
            on_wavetable(
                &with_descriptor(&noise, EXACT_WAVETABLE, exact_descriptor_of(&triangle)),
                OSCILLATOR,
                wavetable,
                noise_descriptor,
            ),
            &[held(NOISE, C4)],
        );
    }
    for (name, wavetable) in [("n2c tri+nz wt3", 3), ("n2d tri+nz wt1", 1)] {
        let triangle_and_noise = on_wavetable(
            &with_oscillator(&triangle, SECOND, oscillator_of(&noise), ROOT),
            SECOND,
            wavetable,
            noise_descriptor,
        );
        cart.against(
            name,
            gated(
                &gated(&triangle_and_noise, &[(OSCILLATOR, LOUD)], 1, &ON_OFF),
                &[(SECOND, LOUD)],
                2,
                &OFF_ON,
            ),
            &[alternating(loud(C4, TRIANGLE), loud(C4, NOISE))],
        );
    }
}

fn oscillators_on_the_root(cart: &mut ProbeCart) {
    let triangle = built_in(TRIANGLE);
    let fifth = tuned(
        &with_oscillator(&triangle, SECOND, oscillator_of(&triangle), ROOT),
        SECOND,
        FIFTH,
    );
    cart.against(
        "n3a two on root",
        fifth.clone(),
        &[held(TRIANGLE, C4), held(TRIANGLE, G4)],
    );
    cart.against(
        "n3b three root",
        tuned(
            &with_oscillator(
                &tuned(&fifth, SECOND, MAJOR_THIRD),
                THIRD,
                oscillator_of(&triangle),
                ROOT,
            ),
            THIRD,
            FIFTH,
        ),
        &[held(TRIANGLE, C4), held(TRIANGLE, E4), held(TRIANGLE, G4)],
    );
}

fn phaser_pairs(cart: &mut ProbeCart) {
    let phaser = built_in(PHASER);
    let phaser_stepping = stepping(PHASER, C4, &MAJOR_CHORD);
    cart.against(
        "n4a gate parent",
        gated(&phaser, &[(OSCILLATOR, LOUD)], 1, &ON_OFF),
        &[on_and_off(PHASER, C4, LOUD)],
    );
    cart.against(
        "n4b parent tuned",
        tune_stepping(&phaser, &[OSCILLATOR], 1, &MAJOR_CHORD),
        std::slice::from_ref(&phaser_stepping),
    );
    cart.against(
        "n4c both tuned",
        tune_stepping(&phaser, &[OSCILLATOR, SECOND], 1, &MAJOR_CHORD),
        std::slice::from_ref(&phaser_stepping),
    );
    cart.against(
        "n4d pair on root",
        tune_stepping(
            &under(&phaser, SECOND, ROOT),
            &[OSCILLATOR, SECOND],
            1,
            &MAJOR_CHORD,
        ),
        std::slice::from_ref(&phaser_stepping),
    );
    cart.against(
        "n4e both gated",
        gated(&phaser, &[(OSCILLATOR, LOUD), (SECOND, HALF)], 1, &ON_OFF),
        &[on_and_off(PHASER, C4, LOUD)],
    );
}

fn louder_than_full(cart: &mut ProbeCart) {
    let noise = built_in(NOISE);
    let reference = alternating(at(C4, NOISE, LOUD), at(C4, NOISE, LOUDEST));
    cart.against(
        "n5a noise env 40",
        gated(&noise, &[(OSCILLATOR, LOUDEST)], 1, &LOUD_THEN_LOUDEST),
        std::slice::from_ref(&reference),
    );
    let loudest = cart.instrument("n5b noise osc 40", at_volume(&noise, OSCILLATOR, LOUDEST));
    cart.played(
        "n5b noise osc 40",
        &alternating(loud(C4, NOISE), loud(C4, loudest)),
        &[reference],
    );
}

fn probe() -> ProbeCart {
    let mut cart = ProbeCart::new();
    shared_envelopes(&mut cart);
    second_wavetables(&mut cart);
    oscillators_on_the_root(&mut cart);
    phaser_pairs(&mut cart);
    louder_than_full(&mut cart);
    cart
}

fn probe_instrument(cart: &[u8], name: &str) -> PicotronInstrument {
    let image = music_image(cart, PROBE_MUSIC_FILE);
    (0..INSTRUMENT_SLOTS)
        .map(|slot| image.instrument(slot))
        .find(|instrument| instrument.name() == name)
        .unwrap_or_else(|| panic!("no instrument named {name}"))
}

fn semitones_per_step(instrument: &PicotronInstrument, node: usize) -> Vec<f32> {
    let speed = usize::from(SPEED);
    played_ticks(instrument, node, speed * MAJOR_CHORD.len())
        .chunks(speed)
        .map(|step| step[0].semitones)
        .collect()
}

#[test]
fn each_shared_tune_probe_steps_both_oscillators_through_the_chord() {
    let cart = probe().cart();
    let chord = MAJOR_CHORD.map(f32::from);

    for name in ["n1a shared tune", "n4c both tuned", "n4d pair on root"] {
        let instrument = probe_instrument(&cart, name);
        for node in [OSCILLATOR, SECOND] {
            assert_eq!(
                semitones_per_step(&instrument, node),
                chord,
                "{name} {node}"
            );
        }
    }
}

#[test]
fn each_second_wavetable_probe_reads_the_noise_table_as_the_built_in_noise_does() {
    let cart = probe().cart();
    let noise_table = played_tables(&built_in(NOISE), OSCILLATOR, 1);
    let triangle_table = played_tables(&built_in(TRIANGLE), OSCILLATOR, 1);

    for name in ["n2a noise wt3", "n2b noise wt1"] {
        let instrument = probe_instrument(&cart, name);
        assert_eq!(
            played_tables(&instrument, OSCILLATOR, 1),
            noise_table,
            "{name}"
        );
    }
    for name in ["n2c tri+nz wt3", "n2d tri+nz wt1"] {
        let instrument = probe_instrument(&cart, name);
        assert_eq!(
            played_tables(&instrument, OSCILLATOR, 1),
            triangle_table,
            "{name}"
        );
        assert_eq!(played_tables(&instrument, SECOND, 1), noise_table, "{name}");
    }
}

#[test]
fn every_probe_track_plays_a_probe_instrument_or_a_built_in_one() {
    let probe = probe();
    let image = music_image(&probe.cart(), PROBE_MUSIC_FILE);
    let named = |slot: u8| !image.instrument(usize::from(slot)).name().is_empty();

    for entry in &probe.entries {
        for &track in &entry.tracks {
            let played: Vec<u8> = image.track(track).rows[..TRACK_ROWS]
                .iter()
                .filter(|row| row.instrument != PicotronRow::EMPTY)
                .map(|row| row.instrument)
                .collect();
            assert!(!played.is_empty(), "{}", entry.name);
            assert!(played.iter().all(|&slot| named(slot)), "{}", entry.name);
        }
    }
}

#[test]
#[ignore = "writes the noise and phaser probe Picotron Cart into PROBE_DIR"]
fn write_the_noise_and_phaser_probe_cart() {
    let directory = std::env::var_os("PROBE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../probe"));
    std::fs::create_dir_all(&directory).unwrap();
    let probe = probe();
    std::fs::write(directory.join(PROBE_CART_NAME), probe.cart()).unwrap();
    for entry in &probe.entries {
        println!(
            "{:<18} tracks {:?} pattern {}",
            entry.name, entry.tracks, entry.pattern
        );
    }
}
