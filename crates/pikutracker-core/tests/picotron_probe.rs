mod picotron_support;

use picotron_support::envelope_playback::played_ticks;
use picotron_support::{MUSIC_FILE, exported, music_image, note, project_playing};
use pikutracker_core::picotron_cart::{
    INSTRUMENT_BYTES, MusicImage, PATTERN_CHANNELS, PicotronCart, PicotronEnvelope,
    PicotronInstrument, PicotronKnob, PicotronParameter, PicotronPattern, PicotronRow,
    PicotronTrack, Section, TRACK_ROWS,
};
use pikutracker_core::picotron_export::{BUILT_IN_INSTRUMENTS, built_in_instrument};
use std::path::PathBuf;

const PROBE_MUSIC_FILE: &str = "sfx/0.sfx";
const PROBE_CART_NAME: &str = "data-envelope-probe.p64";
const MUSIC_FILE_METADATA: &str = "pod";
const INSTRUMENT_SLOTS: usize = 64;
const FIRST_PROBE_INSTRUMENT: u8 = 8;
const ROOT: usize = 0;
const OSCILLATOR: usize = 1;
const TRIANGLE: u8 = 0;
const EXACT_TABLE_HEIGHT_AT: usize = 0x1EB;
const ADVANCED_OPTIONS: u8 = 0x10;
const LOUD: u8 = 0x30;
const C3: u8 = 36;
const DROP: u8 = b'-';
const C4: u8 = 48;
const D4: u8 = 50;
const E4: u8 = 52;
const F4: u8 = 53;
const G4: u8 = 55;
const FULL_TUNE_FROM: u8 = 0x80;
const FULL_TUNE_TO: u8 = 0x7F;
const NARROW_TUNE_FROM: i8 = -24;
const NARROW_TUNE_TO: i8 = 24;
const SCALE_TUNE_TO: i8 = 24;
const LEVELS: f32 = 255.0;
const ARPEGGIO: [i8; 5] = [0, 3, 7, 12, -12];
const MAJOR_CHORD: [i8; 4] = [0, 4, 7, 12];
const LONG_SPEEDS: [u8; 4] = [9, 16, 24, 32];
const HEARD_IN_TIME_SPEEDS: [u8; 2] = [9, 16];
const RATE_SPEEDS: [u8; 7] = [16, 17, 20, 24, 32, 48, 64];
const IN_TIME_PAIRS: [(u8, u8); 8] = [
    (18, 20),
    (20, 24),
    (24, 32),
    (28, 40),
    (32, 48),
    (40, 80),
    (48, 112),
    (64, 176),
];
const CHROMATIC_CLIMB: [i8; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
const TWO_OCTAVES_UP: [i8; 16] = [0, 2, 4, 5, 7, 9, 11, 12, 14, 16, 17, 19, 21, 23, 24, 24];
const TWO_OCTAVES_DOWN: [i8; 16] = [24, 23, 21, 19, 17, 16, 14, 12, 11, 9, 7, 5, 4, 2, 0, 0];
const SHAPES: u8 = 6;
const WAVE_ON_ENTRIES: [u8; 6] = [2, 45, 88, 130, 173, 216];
const WAVE_BETWEEN_ENTRIES: [u8; 6] = [21, 64, 106, 149, 192, 234];

struct ProbeEntry {
    name: String,
    instruments: Vec<u8>,
    tracks: Vec<usize>,
    pattern: Option<usize>,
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

    fn pattern(&mut self, tracks: &[usize]) -> usize {
        let index = self.next_pattern;
        let channels: [u8; PATTERN_CHANNELS] =
            std::array::from_fn(|channel| tracks.get(channel).map_or(0, |&track| track as u8));
        let mask = (1u8 << tracks.len()) - 1;
        self.image
            .set_pattern(index, PicotronPattern::new(channels, 0, mask));
        self.next_pattern += 1;
        index
    }

    fn entry(&mut self, name: &str, instruments: &[u8], tracks: &[usize], pattern: Option<usize>) {
        self.entries.push(ProbeEntry {
            name: name.to_owned(),
            instruments: instruments.to_vec(),
            tracks: tracks.to_vec(),
            pattern,
        });
    }

    fn against_reference(
        &mut self,
        name: &str,
        instrument: PicotronInstrument,
        probe: impl Fn(u8) -> PicotronTrack,
        reference: &PicotronTrack,
    ) {
        let slot = self.instrument(name, instrument);
        let probe = self.track(&probe(slot));
        let reference = self.track(reference);
        let pattern = self.pattern(&[probe, reference]);
        self.entry(name, &[slot], &[probe, reference], Some(pattern));
    }

    fn alone(
        &mut self,
        name: &str,
        instrument: PicotronInstrument,
        probe: impl Fn(u8) -> PicotronTrack,
    ) {
        let slot = self.instrument(name, instrument);
        let probe = self.track(&probe(slot));
        let pattern = self.pattern(&[probe]);
        self.entry(name, &[slot], &[probe], Some(pattern));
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

fn row(pitch: u8, instrument: u8) -> PicotronRow {
    PicotronRow {
        pitch,
        instrument,
        volume: LOUD,
        effect: 0,
        parameter: 0,
    }
}

fn held(speed: u8, instrument: u8, pitch: u8) -> PicotronTrack {
    let mut track = PicotronTrack::new(speed);
    holding(&mut track, 0..TRACK_ROWS, row(pitch, instrument));
    track
}

fn holding(track: &mut PicotronTrack, rows: std::ops::Range<usize>, note: PicotronRow) {
    for slot in &mut track.rows[rows] {
        *slot = note;
    }
}

fn stepping(speed: u8, instrument: u8, from: u8, semitones: &[i8]) -> PicotronTrack {
    let mut track = PicotronTrack::new(speed);
    for (index, slot) in track.rows.iter_mut().enumerate() {
        let offset = semitones[index % semitones.len()];
        *slot = row(from.wrapping_add_signed(offset), instrument);
    }
    track
}

fn values(leading: &[u8]) -> [u8; 16] {
    std::array::from_fn(|index| leading.get(index).copied().unwrap_or(0))
}

fn looping(leading: &[u8], speed: u8) -> PicotronEnvelope {
    PicotronEnvelope {
        loop_start: 0,
        loop_end: leading.len() as u8,
        ..PicotronEnvelope::data(values(leading), speed)
    }
}

fn once(leading: &[u8], speed: u8) -> PicotronEnvelope {
    PicotronEnvelope::data(values(leading), speed)
}

fn on_envelope(flags: u8, range_start: u8, value: u8, envelope_index: usize) -> PicotronParameter {
    PicotronParameter {
        flags: flags | PicotronParameter::OBSERVES_ENVELOPE,
        value,
        range_start,
        envelope_index: envelope_index as u8,
        scale: 0,
    }
}

fn full_range_levels(semitones: &[i8]) -> Vec<u8> {
    semitones
        .iter()
        .map(|&offset| (i16::from(offset) + 128) as u8)
        .collect()
}

fn levels_over(from: i8, to: i8, semitones: &[i8]) -> Vec<u8> {
    let span = f32::from(to) - f32::from(from);
    semitones
        .iter()
        .map(|&offset| ((f32::from(offset) - f32::from(from)) * LEVELS / span).round() as u8)
        .collect()
}

fn triangle() -> PicotronInstrument {
    built_in_instrument(&BUILT_IN_INSTRUMENTS[usize::from(TRIANGLE)])
}

fn with_tune(
    mut instrument: PicotronInstrument,
    tune: PicotronParameter,
    index: usize,
    envelope: &PicotronEnvelope,
) -> PicotronInstrument {
    instrument.set_parameter(OSCILLATOR, PicotronKnob::Tune, tune);
    instrument.set_envelope(index, envelope);
    instrument
}

fn full_tune(index: usize) -> PicotronParameter {
    on_envelope(
        PicotronParameter::ADD | PicotronParameter::QUANTIZED,
        FULL_TUNE_FROM,
        FULL_TUNE_TO,
        index,
    )
}

fn tune_over(from: i8, to: i8, index: usize) -> PicotronParameter {
    on_envelope(
        PicotronParameter::ADD | PicotronParameter::QUANTIZED,
        from as u8,
        to as u8,
        index,
    )
}

fn arpeggiating(semitones: &[i8], speed: u8, index: usize) -> PicotronInstrument {
    with_tune(
        triangle(),
        full_tune(index),
        index,
        &looping(&full_range_levels(semitones), speed),
    )
}

fn with_vol(
    mut instrument: PicotronInstrument,
    index: usize,
    envelope: &PicotronEnvelope,
) -> PicotronInstrument {
    instrument.set_parameter(
        OSCILLATOR,
        PicotronKnob::Vol,
        on_envelope(PicotronParameter::MULTIPLY, 0, LOUD, index),
    );
    instrument.set_envelope(index, envelope);
    instrument
}

fn with_table_height(instrument: &PicotronInstrument, height: u8) -> PicotronInstrument {
    let mut bytes: [u8; INSTRUMENT_BYTES] = instrument.bytes().try_into().unwrap();
    bytes[EXACT_TABLE_HEIGHT_AT] = height;
    PicotronInstrument::new(bytes)
}

fn wave_through(height: u8, positions: &[u8]) -> PicotronInstrument {
    let mut instrument = with_table_height(&triangle(), height);
    instrument.set_parameter(OSCILLATOR, PicotronKnob::Wave, on_envelope(0, 0, 0xFF, 1));
    instrument.set_envelope(1, &looping(positions, 16));
    instrument
}

fn through_the_next_envelope(flags: u8) -> PicotronInstrument {
    let mut instrument = triangle();
    instrument.set_parameter(
        OSCILLATOR,
        PicotronKnob::Tune,
        tune_over(0, SCALE_TUNE_TO, 1),
    );
    instrument.set_envelope(
        1,
        &PicotronEnvelope {
            flags,
            loop_end: 32,
            ..once(&levels_over(0, SCALE_TUNE_TO, &TWO_OCTAVES_UP), 8)
        },
    );
    instrument.set_envelope(
        2,
        &once(&levels_over(0, SCALE_TUNE_TO, &TWO_OCTAVES_DOWN), 8),
    );
    instrument
}

fn fading() -> PicotronInstrument {
    let mut instrument = with_vol(
        with_tune(
            triangle(),
            full_tune(3),
            3,
            &looping(&full_range_levels(&[0, 7, 0]), 24),
        ),
        2,
        &looping(&[255, 128, 0], 24),
    );
    instrument.set_parameter(
        ROOT,
        PicotronKnob::Vol,
        on_envelope(PicotronParameter::MULTIPLY, 0, LOUD, 1),
    );
    instrument.set_envelope(
        1,
        &PicotronEnvelope {
            flags: PicotronEnvelope::LERP,
            ..looping(&[0, 255, 0], 24)
        },
    );
    instrument
}

fn ramping_across_values() -> PicotronInstrument {
    let mut instrument = with_tune(
        triangle(),
        full_tune(3),
        3,
        &looping(&full_range_levels(&MAJOR_CHORD), 16),
    );
    instrument.set_parameter(
        ROOT,
        PicotronKnob::Vol,
        on_envelope(PicotronParameter::MULTIPLY, 0, LOUD, 1),
    );
    instrument.set_envelope(
        1,
        &PicotronEnvelope {
            flags: PicotronEnvelope::LERP,
            ..looping(&[255, 255, 255, 0], 16)
        },
    );
    instrument
}

fn running_out(semitones: &[i8]) -> PicotronInstrument {
    with_vol(
        with_tune(
            triangle(),
            full_tune(1),
            1,
            &once(&full_range_levels(semitones), 6),
        ),
        2,
        &once(&[255; 4], 6),
    )
}

fn climbing(speed: u8) -> PicotronInstrument {
    with_tune(
        triangle(),
        full_tune(1),
        1,
        &once(&full_range_levels(&CHROMATIC_CLIMB), speed),
    )
}

fn held_until_the_last_row(speed: u8, instrument: u8) -> PicotronTrack {
    let mut track = held(speed, instrument, C4);
    track.rows[TRACK_ROWS - 1] = PicotronRow {
        volume: 0,
        ..PicotronRow::BLANK
    };
    track
}

fn climbing_once(speed: u8) -> PicotronTrack {
    let mut track = PicotronTrack::new(speed);
    for (slot, &offset) in track.rows.iter_mut().zip(&CHROMATIC_CLIMB) {
        *slot = row(C3.wrapping_add_signed(offset), TRIANGLE);
    }
    track
}

fn with_effects(instrument: u8) -> PicotronTrack {
    let mut track = held(16, instrument, G4);
    holding(&mut track, 0..8, row(C4, instrument));
    track.rows[8] = PicotronRow {
        effect: b's',
        ..row(G4, instrument)
    };
    holding(
        &mut track,
        16..32,
        PicotronRow {
            effect: b'v',
            ..row(G4, instrument)
        },
    );
    track
}

fn at_volumes(instrument: u8) -> PicotronTrack {
    let mut track = PicotronTrack::new(16);
    for (at, pitch, volume) in [
        (0, C4, 0x40),
        (16, D4, 0x20),
        (32, E4, 0x08),
        (48, F4, 0x40),
    ] {
        holding(
            &mut track,
            at..at + 16,
            PicotronRow {
                volume,
                ..row(pitch, instrument)
            },
        );
    }
    track
}

fn retriggering(first: u8, second: u8) -> PicotronTrack {
    let mut track = PicotronTrack::new(16);
    holding(&mut track, 0..16, row(C4, first));
    holding(&mut track, 16..24, row(E4, first));
    track.rows[24] = PicotronRow {
        volume: 0,
        ..PicotronRow::BLANK
    };
    holding(&mut track, 25..32, row(E4, first));
    holding(&mut track, 32..48, row(E4, second));
    track
}

fn dropping(instrument: u8) -> PicotronTrack {
    let mut track = PicotronTrack::new(16);
    let alternating = |row: usize| if row.is_multiple_of(2) { C4 } else { D4 };
    for (index, slot) in track.rows.iter_mut().enumerate() {
        let pitch = if index < 16 || (32..48).contains(&index) {
            C4
        } else {
            alternating(index)
        };
        let effect = if index < 32 { DROP } else { 0 };
        *slot = PicotronRow {
            effect,
            ..row(pitch, instrument)
        };
    }
    track
}

fn dropping_with_instrument_unset(instrument: u8) -> PicotronTrack {
    let mut track = PicotronTrack::new(16);
    for (index, slot) in track.rows[..32].iter_mut().enumerate() {
        let starts_half = index % 16 == 0;
        let pitch = if !starts_half && index % 2 == 1 {
            D4
        } else {
            C4
        };
        *slot = PicotronRow {
            instrument: if starts_half {
                instrument
            } else {
                PicotronRow::EMPTY
            },
            effect: if index < 16 { DROP } else { 0 },
            ..row(pitch, instrument)
        };
    }
    track
}

fn dropping_between_twins(first: u8, second: u8) -> PicotronTrack {
    let mut track = PicotronTrack::new(16);
    for (index, slot) in track.rows[..32].iter_mut().enumerate() {
        let instrument = match index {
            0..16 if index % 2 == 1 => second,
            0..20 => first,
            _ => second,
        };
        *slot = PicotronRow {
            effect: DROP,
            ..row(C4, instrument)
        };
    }
    track
}

fn probe() -> ProbeCart {
    let mut cart = ProbeCart::new();
    cart.against_reference(
        "1a tune full",
        arpeggiating(&ARPEGGIO, 16, 1),
        |slot| held(16, slot, C4),
        &stepping(16, TRIANGLE, C3, &ARPEGGIO),
    );
    cart.against_reference(
        "1b tune narrow",
        with_tune(
            triangle(),
            tune_over(NARROW_TUNE_FROM, NARROW_TUNE_TO, 1),
            1,
            &looping(
                &levels_over(NARROW_TUNE_FROM, NARROW_TUNE_TO, &ARPEGGIO),
                16,
            ),
        ),
        |slot| held(16, slot, C4),
        &stepping(16, TRIANGLE, C3, &ARPEGGIO),
    );
    for speed in LONG_SPEEDS {
        cart.against_reference(
            &format!("2 spd {speed}"),
            arpeggiating(&MAJOR_CHORD, speed, 1),
            |slot| held(speed, slot, C4),
            &stepping(speed, TRIANGLE, C3, &MAJOR_CHORD),
        );
    }
    let speed_0 = cart.instrument("s0 spd 0", arpeggiating(&MAJOR_CHORD, 0, 1));
    for track_speed in [4, 12] {
        let probe = cart.track(&held(track_speed, speed_0, C4));
        let reference = cart.track(&stepping(track_speed, TRIANGLE, C3, &MAJOR_CHORD));
        let pattern = cart.pattern(&[probe, reference]);
        cart.entry(
            &format!("s0 track spd {track_speed}"),
            &[speed_0],
            &[probe, reference],
            Some(pattern),
        );
    }
    let shapes = (0..SHAPES).collect::<Vec<_>>();
    let mut one_shape_per_row = PicotronTrack::new(16);
    for (index, slot) in one_shape_per_row.rows.iter_mut().enumerate() {
        *slot = row(C4, shapes[index % shapes.len()]);
    }
    for (name, height, positions) in [
        ("3a wave h6", SHAPES, WAVE_ON_ENTRIES),
        ("3b wave h5", SHAPES - 1, WAVE_ON_ENTRIES),
        ("3c wave h6 mid", SHAPES, WAVE_BETWEEN_ENTRIES),
    ] {
        cart.against_reference(
            name,
            wave_through(height, &positions),
            |slot| held(16, slot, C4),
            &one_shape_per_row,
        );
    }
    for index in 5..8 {
        cart.against_reference(
            &format!("4 env {index}"),
            arpeggiating(&MAJOR_CHORD, 8, index),
            |slot| held(8, slot, C4),
            &stepping(8, TRIANGLE, C3, &MAJOR_CHORD),
        );
    }
    cart.alone("5a lp1 32", through_the_next_envelope(0), |slot| {
        held(16, slot, C4)
    });
    cart.alone(
        "5b lp1 32 0x10",
        through_the_next_envelope(ADVANCED_OPTIONS),
        |slot| held(16, slot, C4),
    );
    cart.alone("6 fades", fading(), |slot| held(16, slot, C4));
    cart.alone(
        "7 slide vib",
        arpeggiating(&MAJOR_CHORD, 4, 1),
        with_effects,
    );
    cart.alone(
        "8 track vol",
        with_vol(
            arpeggiating(&MAJOR_CHORD[..3], 8, 1),
            2,
            &looping(&[255, 170, 85], 8),
        ),
        at_volumes,
    );
    let rising = cart.instrument("9a retrig up", running_out(&MAJOR_CHORD));
    let falling = cart.instrument("9b retrig down", running_out(&[12, 7, 4, 0]));
    let track = cart.track(&retriggering(rising, falling));
    let pattern = cart.pattern(&[track]);
    cart.entry("9 retrig", &[rising, falling], &[track], Some(pattern));
    cart.alone("s1 spd 1", arpeggiating(&MAJOR_CHORD, 1, 1), |slot| {
        held(16, slot, C4)
    });
    cart.against_reference(
        "10 lerp steps",
        ramping_across_values(),
        |slot| held(16, slot, C4),
        &stepping(16, TRIANGLE, C3, &MAJOR_CHORD),
    );
    cart.alone("11 drop", running_out(&MAJOR_CHORD), dropping);
    cart.alone(
        "12a drop unset",
        running_out(&MAJOR_CHORD),
        dropping_with_instrument_unset,
    );
    let first_twin = cart.instrument("12b drop twin x", running_out(&MAJOR_CHORD));
    let second_twin = cart.instrument("12b drop twin y", running_out(&MAJOR_CHORD));
    let track = cart.track(&dropping_between_twins(first_twin, second_twin));
    let pattern = cart.pattern(&[track]);
    cart.entry(
        "12b drop twins",
        &[first_twin, second_twin],
        &[track],
        Some(pattern),
    );
    for speed in RATE_SPEEDS {
        cart.against_reference(
            &format!("13 rate spd {speed}"),
            climbing(speed),
            |slot| held_until_the_last_row(speed, slot),
            &climbing_once(speed),
        );
    }
    for (envelope_speed, track_speed) in IN_TIME_PAIRS {
        cart.against_reference(
            &format!("14 {envelope_speed} at {track_speed}"),
            climbing(envelope_speed),
            |slot| held_until_the_last_row(track_speed, slot),
            &climbing_once(track_speed),
        );
    }
    cart
}

fn probe_instrument(cart: &[u8], name: &str) -> PicotronInstrument {
    let image = music_image(cart, PROBE_MUSIC_FILE);
    (0..INSTRUMENT_SLOTS)
        .map(|slot| image.instrument(slot))
        .find(|instrument| instrument.name() == name)
        .unwrap_or_else(|| panic!("no instrument named {name}"))
}

fn semitones_per_value(instrument: &PicotronInstrument, speed: usize, values: usize) -> Vec<f32> {
    played_ticks(instrument, OSCILLATOR, speed * values)
        .chunks(speed)
        .map(|value| {
            assert!(
                value
                    .iter()
                    .all(|tick| tick.semitones == value[0].semitones)
            );
            value[0].semitones
        })
        .collect()
}

#[test]
fn the_full_range_tune_probe_moves_through_the_arpeggio_on_exact_semitones() {
    let cart = probe().cart();

    assert_eq!(
        semitones_per_value(&probe_instrument(&cart, "1a tune full"), 16, 6),
        [0.0, 3.0, 7.0, 12.0, -12.0, 0.0]
    );
}

#[test]
fn each_speed_heard_in_time_holds_each_semitone_for_its_speed() {
    let cart = probe().cart();

    for speed in HEARD_IN_TIME_SPEEDS {
        assert_eq!(
            semitones_per_value(
                &probe_instrument(&cart, &format!("2 spd {speed}")),
                usize::from(speed),
                5
            ),
            [0.0, 4.0, 7.0, 12.0, 0.0],
            "{speed}"
        );
    }
}

#[test]
fn the_rate_probe_at_a_heard_speed_climbs_one_semitone_per_value() {
    let cart = probe().cart();

    assert_eq!(
        semitones_per_value(&probe_instrument(&cart, "13 rate spd 16"), 16, 16),
        CHROMATIC_CLIMB.map(f32::from)
    );
}

#[test]
fn every_probe_track_plays_a_probe_instrument_or_a_built_in_one() {
    let probe = probe();
    let image = music_image(&probe.cart(), PROBE_MUSIC_FILE);
    let named = |slot: u8| !image.instrument(usize::from(slot)).name().is_empty();

    for entry in &probe.entries {
        for &track in &entry.tracks {
            let played = image.track(track).rows[..TRACK_ROWS]
                .iter()
                .filter(|row| row.instrument != PicotronRow::EMPTY)
                .map(|row| row.instrument)
                .collect::<Vec<_>>();
            assert!(!played.is_empty(), "{}", entry.name);
            assert!(played.iter().all(|&slot| named(slot)), "{}", entry.name);
        }
    }
}

#[test]
fn every_probe_note_is_written_on_each_row_it_is_held() {
    let probe = probe();
    let image = music_image(&probe.cart(), PROBE_MUSIC_FILE);

    for entry in &probe.entries {
        for &track in &entry.tracks {
            let rows = &image.track(track).rows[..TRACK_ROWS];
            let last_played = rows
                .iter()
                .rposition(|row| row.pitch != PicotronRow::EMPTY)
                .unwrap();
            assert!(
                rows[..=last_played]
                    .iter()
                    .all(|row| row.pitch != PicotronRow::EMPTY || row.volume == 0),
                "{}",
                entry.name
            );
        }
    }
}

#[test]
#[ignore = "writes the probe Picotron Cart into PROBE_DIR"]
fn write_the_data_envelope_probe_cart() {
    let directory = std::env::var_os("PROBE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../probe"));
    std::fs::create_dir_all(&directory).unwrap();
    let probe = probe();
    std::fs::write(directory.join(PROBE_CART_NAME), probe.cart()).unwrap();
    for entry in &probe.entries {
        println!(
            "{:<18} instruments {:?} tracks {:?} pattern {:?}",
            entry.name, entry.instruments, entry.tracks, entry.pattern
        );
    }
}
