mod picotron_support;

use picotron_support::envelope_playback::{PlayedTick, played_ticks};
use picotron_support::{PICOTUNES, music_image};
use pikutracker_core::picotron_cart::{
    INSTRUMENT_BYTES, MusicImage, PicotronEnvelope, PicotronInstrument, PicotronKnob,
    PicotronParameter,
};

const OSCILLATOR: usize = 1;

fn data_envelope(values: [u8; 16], speed: u8, loop_start: u8, loop_end: u8) -> PicotronEnvelope {
    PicotronEnvelope {
        loop_start,
        loop_end,
        ..PicotronEnvelope::data(values, speed)
    }
}

fn on_envelope(flags: u8, range_start: u8, value: u8, envelope_index: u8) -> PicotronParameter {
    PicotronParameter {
        flags: flags | PicotronParameter::OBSERVES_ENVELOPE,
        value,
        range_start,
        envelope_index,
        scale: 0,
    }
}

#[test]
fn an_instrument_with_data_envelopes_on_vol_tune_and_wave_round_trips_through_a_music_file() {
    let mut instrument = PicotronInstrument::new([0; INSTRUMENT_BYTES]);
    let vol = on_envelope(PicotronParameter::MULTIPLY, 0x00, 0x30, 1);
    let tune = on_envelope(
        PicotronParameter::ADD | PicotronParameter::QUANTIZED,
        0x80,
        0x7F,
        2,
    );
    let wave = PicotronParameter {
        scale: 0x40,
        ..on_envelope(0, 0x00, 0xFF, 3)
    };
    let vol_envelope = data_envelope(
        [255, 170, 85, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        9,
        1,
        3,
    );
    let tune_envelope = data_envelope(
        [128, 131, 135, 140, 116, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        16,
        0,
        0,
    );
    let wave_envelope = PicotronEnvelope {
        start_index: 2,
        ..data_envelope(
            [0, 51, 102, 153, 204, 255, 0, 0, 0, 0, 0, 0, 0, 0, 0, 7],
            32,
            0,
            5,
        )
    };
    instrument.set_parameter(OSCILLATOR, PicotronKnob::Vol, vol);
    instrument.set_parameter(OSCILLATOR, PicotronKnob::Tune, tune);
    instrument.set_parameter(OSCILLATOR, PicotronKnob::Wave, wave);
    instrument.set_envelope(1, &vol_envelope);
    instrument.set_envelope(2, &tune_envelope);
    instrument.set_envelope(3, &wave_envelope);
    instrument.set_name("bass");
    let mut image = MusicImage::blank();
    image.set_instrument(9, &instrument);

    let read = MusicImage::from_music_file(&image.to_music_file("")).unwrap();

    let read = read.instrument(9);
    assert_eq!(read.bytes(), instrument.bytes());
    assert_eq!(read.parameter(OSCILLATOR, PicotronKnob::Vol), vol);
    assert_eq!(read.parameter(OSCILLATOR, PicotronKnob::Tune), tune);
    assert_eq!(read.parameter(OSCILLATOR, PicotronKnob::Wave), wave);
    assert_eq!(read.envelope(1), vol_envelope);
    assert_eq!(read.envelope(2), tune_envelope);
    assert_eq!(read.envelope(3), wave_envelope);
}

#[test]
fn an_instrument_saved_by_picotron_reads_its_data_envelopes_and_their_parameters() {
    let instrument = music_image(PICOTUNES, "sfx/10_travel.sfx").instrument(9);

    assert_eq!(
        instrument.envelope(0),
        PicotronEnvelope {
            flags: PicotronEnvelope::LERP,
            ..PicotronEnvelope::data(
                [
                    0xFF, 0xAA, 0x7A, 0x5F, 0x45, 0x2A, 0x1A, 0x15, 0x0F, 0x0A, 0x05, 0, 0, 0, 0, 0
                ],
                2
            )
        }
    );
    assert_eq!(
        instrument.envelope(1),
        PicotronEnvelope::data([0xFF, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], 3)
    );
    assert_eq!(
        instrument.parameter(OSCILLATOR, PicotronKnob::Tune),
        on_envelope(
            PicotronParameter::ADD | PicotronParameter::QUANTIZED,
            0xCF,
            0xD6,
            1
        )
    );
    assert_eq!(
        instrument.parameter(2, PicotronKnob::Wave),
        on_envelope(0, 0x68, 0xBE, 2)
    );
}

#[test]
fn rewriting_what_picotron_saved_changes_no_byte() {
    let saved = music_image(PICOTUNES, "sfx/10_travel.sfx").instrument(9);
    let mut rewritten = saved.clone();

    for index in 0..PicotronEnvelope::COUNT {
        rewritten.set_envelope(index, &saved.envelope(index));
    }
    for node in 0..8 {
        for knob in PicotronKnob::ALL {
            rewritten.set_parameter(node, knob, saved.parameter(node, knob));
        }
    }

    assert_eq!(rewritten, saved);
}

fn instrument_with(
    vol: PicotronParameter,
    tune: PicotronParameter,
    wave: PicotronParameter,
    envelopes: &[(usize, PicotronEnvelope)],
) -> PicotronInstrument {
    let mut instrument = PicotronInstrument::new([0; INSTRUMENT_BYTES]);
    instrument.set_parameter(OSCILLATOR, PicotronKnob::Vol, vol);
    instrument.set_parameter(OSCILLATOR, PicotronKnob::Tune, tune);
    instrument.set_parameter(OSCILLATOR, PicotronKnob::Wave, wave);
    for (index, envelope) in envelopes {
        instrument.set_envelope(*index, envelope);
    }
    instrument
}

fn fixed(flags: u8, value: u8) -> PicotronParameter {
    PicotronParameter {
        flags,
        value,
        range_start: 0,
        envelope_index: 0,
        scale: 0,
    }
}

fn quantized_tune_from(range_start: u8, value: u8, envelope_index: u8) -> PicotronParameter {
    on_envelope(
        PicotronParameter::ADD | PicotronParameter::QUANTIZED,
        range_start,
        value,
        envelope_index,
    )
}

fn values(leading: &[u8]) -> [u8; 16] {
    std::array::from_fn(|index| leading.get(index).copied().unwrap_or(0))
}

fn tick(semitones: f32, volume: f32, wave: f32) -> PlayedTick {
    PlayedTick {
        semitones,
        volume,
        wave,
    }
}

#[test]
fn data_envelope_tune_and_wave_hold_each_value_for_spd_ticks() {
    let instrument = instrument_with(
        fixed(PicotronParameter::MULTIPLY, 0x30),
        quantized_tune_from(0x80, 0x7F, 1),
        on_envelope(0, 0x00, 0xFF, 2),
        &[
            (
                1,
                PicotronEnvelope::data(values(&[128, 131, 135, 140, 116]), 3),
            ),
            (
                2,
                PicotronEnvelope::data(values(&[0, 64, 128, 192, 255]), 3),
            ),
        ],
    );

    let played = played_ticks(&instrument, OSCILLATOR, 15);

    let expected: Vec<PlayedTick> = [
        (0.0, 0.0),
        (3.0, 64.0),
        (7.0, 128.0),
        (12.0, 192.0),
        (-12.0, 255.0),
    ]
    .into_iter()
    .flat_map(|(semitones, wave)| [tick(semitones, 48.0, wave); 3])
    .collect();
    assert_eq!(played, expected);
}

fn volume_on(envelope: PicotronEnvelope) -> PicotronInstrument {
    instrument_with(
        on_envelope(PicotronParameter::MULTIPLY, 0x00, 0x30, 1),
        fixed(PicotronParameter::ADD | PicotronParameter::QUANTIZED, 0),
        fixed(0, 0),
        &[(1, envelope)],
    )
}

fn volumes(instrument: &PicotronInstrument, ticks: usize) -> Vec<f32> {
    played_ticks(instrument, OSCILLATOR, ticks)
        .into_iter()
        .map(|tick| tick.volume)
        .collect()
}

#[test]
fn a_held_note_loops_from_lp0_back_before_lp1() {
    let instrument = volume_on(data_envelope(values(&[255, 170, 85, 34]), 2, 1, 3));

    assert_eq!(
        volumes(&instrument, 12),
        [
            48.0, 48.0, 32.0, 32.0, 16.0, 16.0, 32.0, 32.0, 16.0, 16.0, 32.0, 32.0
        ]
    );
}

#[test]
fn without_a_loop_the_envelope_reads_zero_after_its_last_index() {
    let instrument = volume_on(PicotronEnvelope::data([255; 16], 1));

    let played = volumes(&instrument, 20);

    assert_eq!(played[..16], [48.0; 16]);
    assert_eq!(played[16..], [0.0; 4]);
}
