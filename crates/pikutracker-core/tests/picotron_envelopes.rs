mod picotron_support;

use picotron_support::{PICOTUNES, music_image};
use pikutracker_core::picotron_cart::{
    INSTRUMENT_BYTES, MusicImage, PicotronEnvelope, PicotronInstrument, PicotronKnob,
    PicotronParameter,
};

const OSCILLATOR: usize = 1;

fn stepped(values: [u8; 16], speed: u8, loop_start: u8, loop_end: u8) -> PicotronEnvelope {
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
    let vol_envelope = stepped(
        [255, 170, 85, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        9,
        1,
        3,
    );
    let tune_envelope = stepped(
        [128, 131, 135, 140, 116, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        16,
        0,
        0,
    );
    let wave_envelope = PicotronEnvelope {
        start_index: 2,
        ..stepped(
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
