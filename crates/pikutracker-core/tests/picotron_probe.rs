mod picotron_support;

use picotron_support::envelope_playback::played_ticks;
use picotron_support::probe_cart::{
    OSCILLATOR, PROBE_MUSIC_FILE, ProbeCart, ROOT, built_in, full_range_levels, full_tune,
    on_envelope, probe_instrument,
};
use picotron_support::{DESCRIPTOR_ENTRIES_BYTE, EXACT_WAVETABLE, descriptor_at, music_image};
use pikutracker_core::picotron_cart::{
    PicotronEnvelope, PicotronInstrument, PicotronKnob, PicotronParameter, PicotronPattern,
    PicotronRow, PicotronTrack, TRACK_ROWS,
};

const PROBE_CART_NAME: &str = "data-envelope-probe.p64";
const TRIANGLE: u8 = 0;
const ADVANCED_OPTIONS: u8 = 0x10;
const LOUD: u8 = 0x30;
const C3: u8 = 36;
const DROP: u8 = b'-';
const C4: u8 = 48;
const D4: u8 = 50;
const E4: u8 = 52;
const F4: u8 = 53;
const G4: u8 = 55;
const NARROW_TUNE_FROM: i8 = -24;
const NARROW_TUNE_TO: i8 = 24;
const SCALE_TUNE_TO: i8 = 24;
const LEVELS: f32 = 255.0;
const ARPEGGIO: [i8; 5] = [0, 3, 7, 12, -12];
const MAJOR_CHORD: [i8; 4] = [0, 4, 7, 12];
const LONG_SPEEDS: [u8; 4] = [9, 16, 24, 32];
const HEARD_IN_TIME_SPEEDS: [u8; 2] = [9, 16];
const RATE_SPEEDS: [u8; 7] = [16, 17, 20, 24, 32, 48, 64];
const FIRST_ROW_PROBE_ROWS: usize = 8;
const SLOW_CLIMB: u8 = 12;
const PAST_THE_END_SPEED: u8 = 48;
const PAST_THE_END_TRACK_SPEED: u8 = 32;
const KICK_PITCH: u8 = 36;
const KICK_VOLUME: u8 = 32;
const KICK_SPEED: u8 = 20;
const KICK_ROWS: usize = 16;
const KICK_EVERY: usize = 4;
const DROP_PARAMETERS: [u8; 6] = [0, 0x10, 0x20, 0x40, 0x80, 0xff];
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

impl ProbeCart {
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
        self.entry(name, &[slot], &[probe, reference], pattern);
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
        self.entry(name, &[slot], &[probe], pattern);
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

fn levels_over(from: i8, to: i8, semitones: &[i8]) -> Vec<u8> {
    let span = f32::from(to) - f32::from(from);
    semitones
        .iter()
        .map(|&offset| ((f32::from(offset) - f32::from(from)) * LEVELS / span).round() as u8)
        .collect()
}

fn triangle() -> PicotronInstrument {
    built_in(TRIANGLE)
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
    let mut instrument = instrument.clone();
    instrument.bytes_mut()[descriptor_at(EXACT_WAVETABLE).start + DESCRIPTOR_ENTRIES_BYTE] = height;
    instrument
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

fn gliding_past_the_last_value() -> PicotronInstrument {
    let mut instrument = with_tune(
        triangle(),
        full_tune(3),
        3,
        &once(&full_range_levels(&CHROMATIC_CLIMB), PAST_THE_END_SPEED),
    );
    instrument.set_parameter(
        ROOT,
        PicotronKnob::Vol,
        on_envelope(PicotronParameter::MULTIPLY, 0, LOUD, 1),
    );
    let mut levels = [255; PicotronEnvelope::VALUES];
    levels[0] = 128;
    instrument.set_envelope(
        1,
        &PicotronEnvelope {
            flags: PicotronEnvelope::LERP,
            ..once(&levels, PAST_THE_END_SPEED)
        },
    );
    instrument
}

fn running_out(semitones: &[i8]) -> PicotronInstrument {
    running_out_at(semitones, 6)
}

fn running_out_at(semitones: &[i8], speed: u8) -> PicotronInstrument {
    with_vol(
        with_tune(
            triangle(),
            full_tune(1),
            1,
            &once(&full_range_levels(semitones), speed),
        ),
        2,
        &once(&[255; 4], speed),
    )
}

fn ending_after(track: &mut PicotronTrack, rows: usize) {
    if rows < TRACK_ROWS {
        track.loop_start = rows as u8;
    }
}

fn kicking(effect: u8, parameter: u8) -> PicotronTrack {
    let mut track = PicotronTrack::new(KICK_SPEED);
    ending_after(&mut track, KICK_ROWS);
    for (index, slot) in track.rows[..KICK_ROWS].iter_mut().enumerate() {
        *slot = if index.is_multiple_of(KICK_EVERY) {
            PicotronRow {
                volume: KICK_VOLUME,
                effect,
                parameter,
                ..row(KICK_PITCH, TRIANGLE)
            }
        } else {
            PicotronRow {
                volume: 0,
                ..PicotronRow::BLANK
            }
        };
    }
    track
}

fn ticking_every(rows: usize, length: usize) -> PicotronTrack {
    let mut track = PicotronTrack::new(16);
    ending_after(&mut track, length);
    for (index, slot) in track.rows[..length].iter_mut().enumerate() {
        *slot = if index % rows == rows / 2 {
            row(C3, TRIANGLE)
        } else {
            PicotronRow {
                volume: 0,
                ..PicotronRow::BLANK
            }
        };
    }
    track
}

fn held_for(rows: usize, instrument: u8) -> PicotronTrack {
    let mut track = PicotronTrack::new(16);
    ending_after(&mut track, rows);
    holding(&mut track, 0..rows, row(C4, instrument));
    track
}

fn held_in_a_loop(rows: usize, instrument: u8) -> PicotronTrack {
    let mut track = held_for(rows, instrument);
    track.loop_start = 0;
    track.loop_end = rows as u8;
    track
}

fn held_in_a_loop_ending_silent(rows: usize, instrument: u8) -> PicotronTrack {
    let mut track = held_in_a_loop(rows, instrument);
    track.rows[rows - 1] = PicotronRow {
        volume: 0,
        ..PicotronRow::BLANK
    };
    track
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
            pattern,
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
    cart.entry("9 retrig", &[rising, falling], &[track], pattern);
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
        pattern,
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
    let wrapping = cart.instrument("15a loop wrap", running_out_at(&MAJOR_CHORD, SLOW_CLIMB));
    let looped = cart.track(&held_in_a_loop(FIRST_ROW_PROBE_ROWS, wrapping));
    let clock = cart.track(&ticking_every(FIRST_ROW_PROBE_ROWS, TRACK_ROWS));
    let pattern = cart.pattern(&[looped, clock]);
    cart.entry("15a loop wrap", &[wrapping], &[looped, clock], pattern);
    let crossing = cart.instrument("15b pattern", running_out_at(&MAJOR_CHORD, SLOW_CLIMB));
    let first = cart.track(&held_for(FIRST_ROW_PROBE_ROWS, crossing));
    let second = cart.track(&held_for(FIRST_ROW_PROBE_ROWS, crossing));
    let clock = cart.track(&ticking_every(FIRST_ROW_PROBE_ROWS, FIRST_ROW_PROBE_ROWS));
    let pattern = cart.pattern_flowing(&[first, clock], PicotronPattern::LOOP_START);
    cart.entry("15b pattern a", &[crossing], &[first, clock], pattern);
    let pattern = cart.pattern_flowing(&[second, clock], PicotronPattern::LOOP_BACK);
    cart.entry("15b pattern b", &[crossing], &[second, clock], pattern);
    let control = cart.instrument("15c loop silent", running_out_at(&MAJOR_CHORD, SLOW_CLIMB));
    let looped = cart.track(&held_in_a_loop_ending_silent(FIRST_ROW_PROBE_ROWS, control));
    let clock = cart.track(&ticking_every(FIRST_ROW_PROBE_ROWS, TRACK_ROWS));
    let pattern = cart.pattern(&[looped, clock]);
    cart.entry("15c loop silent", &[control], &[looped, clock], pattern);
    cart.alone("16 glide end", gliding_past_the_last_value(), |slot| {
        held_until_the_last_row(PAST_THE_END_TRACK_SPEED, slot)
    });
    let track = cart.track(&kicking(0, 0));
    let pattern = cart.pattern(&[track]);
    cart.entry("17 kick plain", &[TRIANGLE], &[track], pattern);
    for parameter in DROP_PARAMETERS {
        let track = cart.track(&kicking(DROP, parameter));
        let pattern = cart.pattern(&[track]);
        cart.entry(
            &format!("17 kick drop {parameter}"),
            &[TRIANGLE],
            &[track],
            pattern,
        );
    }
    cart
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
    probe().assert_every_track_plays_a_named_instrument();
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
    probe().write_into_probe_dir(PROBE_CART_NAME);
}
