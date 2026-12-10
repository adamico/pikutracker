use pikutracker_core::picotron_cart::{
    PicotronEnvelope, PicotronInstrument, PicotronKnob, PicotronParameter, PicotronRow,
};

const ASSUMED_ENVELOPE_FULL_SCALE: f32 = 255.0;
const HEARD_FULL_TUNE_RANGE: (u8, u8) = (0x80, 0x7F);
const HEARD_LONGEST_SPEED: u8 = 64;
const NODE_BYTES: usize = 0x20;
const KIND_BYTE: usize = 0x01;
const WAVETABLE_SHIFT: u8 = 4;
const WAVETABLE_DESCRIPTORS_AT: usize = 0x1E0;
const DESCRIPTOR_BYTES: usize = 4;
const SAMPLE_BYTES: usize = 2;
const WAVE_POSITIONS: f32 = 256.0;
const NODES: usize = 8;
const ROOT: usize = 0;
const PARENT_BYTE: usize = 0x00;
const NODE_KIND_BITS: u8 = 0x0F;
const OSCILLATOR_KIND: u8 = 0x02;

fn assumed_quantized(semitones: f32) -> f32 {
    semitones.round()
}

fn assumed_mapped_onto_range(level: f32, range_start: f32, value: f32) -> f32 {
    range_start + level * (value - range_start)
}

fn assumed_entry(wave: f32, entries: u8) -> usize {
    (wave * f32::from(entries) / WAVE_POSITIONS).floor() as usize
}

fn assumed_scaled_by_its_parents_volume(volume: f32, parent_volume: f32, parent_full: f32) -> f32 {
    volume * parent_volume / parent_full
}

fn heard_step_ticks(speed: u8) -> usize {
    let speed = usize::from(speed);
    match speed {
        0..=16 => speed,
        17..=32 => 2 * speed - 16,
        _ => 4 * speed - 80,
    }
}

fn assumed_loops(envelope: &PicotronEnvelope) -> bool {
    envelope.loop_start < envelope.loop_end
}

fn assumed_next_value_reached_on_the_next_steps_first_tick(tick: usize, speed: usize) -> f32 {
    (tick % speed) as f32 / speed as f32
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayedTick {
    pub semitones: f32,
    pub volume: f32,
    pub wave: f32,
}

pub fn played_ticks(instrument: &PicotronInstrument, node: usize, ticks: usize) -> Vec<PlayedTick> {
    (0..ticks)
        .map(|tick| PlayedTick {
            semitones: played(instrument, node, PicotronKnob::Tune, tick),
            volume: played(instrument, node, PicotronKnob::Vol, tick),
            wave: played(instrument, node, PicotronKnob::Wave, tick),
        })
        .collect()
}

pub fn played_tables(instrument: &PicotronInstrument, node: usize, ticks: usize) -> Vec<usize> {
    let bytes = instrument.bytes();
    let wavetable = usize::from(bytes[node * NODE_BYTES + KIND_BYTE] >> WAVETABLE_SHIFT);
    let at = WAVETABLE_DESCRIPTORS_AT + wavetable * DESCRIPTOR_BYTES;
    let [low, high, size_log2, entries]: [u8; DESCRIPTOR_BYTES] =
        bytes[at..at + DESCRIPTOR_BYTES].try_into().unwrap();
    let address = (usize::from(low) << 8) | (usize::from(high) << 16);
    let entry_bytes = SAMPLE_BYTES << size_log2;
    (0..ticks)
        .map(|tick| {
            let wave = played(instrument, node, PicotronKnob::Wave, tick);
            address + assumed_entry(wave, entries) * entry_bytes
        })
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeardOscillator {
    pub node: usize,
    pub table: usize,
    pub bend: f32,
    pub semitones: f32,
    pub volume: f32,
}

pub fn heard_oscillators(
    instrument: &PicotronInstrument,
    ticks: usize,
) -> Vec<Vec<HeardOscillator>> {
    let bytes = instrument.bytes();
    let oscillators: Vec<usize> = (ROOT + 1..NODES)
        .filter(|&node| bytes[node * NODE_BYTES + KIND_BYTE] & NODE_KIND_BITS == OSCILLATOR_KIND)
        .collect();
    let playing: Vec<(Vec<PlayedTick>, Vec<usize>)> = (0..NODES)
        .map(|node| {
            if oscillators.contains(&node) {
                (
                    played_ticks(instrument, node, ticks),
                    played_tables(instrument, node, ticks),
                )
            } else {
                (Vec::new(), Vec::new())
            }
        })
        .collect();
    (0..ticks)
        .map(|tick| {
            oscillators
                .iter()
                .map(|&node| {
                    let own = playing[node].0[tick];
                    let mut heard = HeardOscillator {
                        node,
                        table: playing[node].1[tick],
                        bend: played(instrument, node, PicotronKnob::Bend, tick),
                        semitones: own.semitones,
                        volume: own.volume,
                    };
                    let mut parent = usize::from(bytes[node * NODE_BYTES + PARENT_BYTE]);
                    while parent != ROOT {
                        let above = playing[parent].0[tick];
                        heard.semitones += above.semitones;
                        heard.volume = assumed_scaled_by_its_parents_volume(
                            heard.volume,
                            above.volume,
                            f32::from(instrument.parameter(parent, PicotronKnob::Vol).value),
                        );
                        parent = usize::from(bytes[parent * NODE_BYTES + PARENT_BYTE]);
                    }
                    heard
                })
                .filter(|heard| heard.volume > 0.0)
                .collect()
        })
        .collect()
}

pub fn heard_volume(row: &PicotronRow, tick: &PlayedTick) -> f32 {
    f32::from(row.volume) * tick.volume
}

fn played(instrument: &PicotronInstrument, node: usize, knob: PicotronKnob, tick: usize) -> f32 {
    let parameter = instrument.parameter(node, knob);
    let as_number = |byte: u8| {
        if is_signed(knob, parameter) {
            f32::from(byte as i8)
        } else {
            f32::from(byte)
        }
    };
    assert_eq!(parameter.scale, 0);
    if knob == PicotronKnob::Tune && parameter.flags & PicotronParameter::OBSERVES_ENVELOPE != 0 {
        assert_eq!(
            (parameter.range_start, parameter.value),
            HEARD_FULL_TUNE_RANGE
        );
    }
    if knob == PicotronKnob::Vol && parameter.flags & PicotronParameter::OBSERVES_ENVELOPE != 0 {
        assert_ne!(parameter.flags & PicotronParameter::MULTIPLY, 0);
    }
    let mapped = if parameter.flags & PicotronParameter::OBSERVES_ENVELOPE == 0 {
        as_number(parameter.value)
    } else {
        let envelope = instrument.envelope(usize::from(parameter.envelope_index));
        let level = level_at(&envelope, tick) / ASSUMED_ENVELOPE_FULL_SCALE;
        assumed_mapped_onto_range(
            level,
            as_number(parameter.range_start),
            as_number(parameter.value),
        )
    };
    if parameter.flags & PicotronParameter::QUANTIZED == 0 {
        mapped
    } else {
        assumed_quantized(mapped)
    }
}

fn is_signed(knob: PicotronKnob, parameter: PicotronParameter) -> bool {
    match knob {
        PicotronKnob::Vol | PicotronKnob::Wave => false,
        PicotronKnob::Tune => parameter.flags & PicotronParameter::MULTIPLY == 0,
        PicotronKnob::Pan | PicotronKnob::Bend | PicotronKnob::Phase => true,
    }
}

fn level_at(envelope: &PicotronEnvelope, tick: usize) -> f32 {
    assert_eq!(envelope.kind, PicotronEnvelope::DATA);
    assert!((1..=HEARD_LONGEST_SPEED).contains(&envelope.speed));
    let speed = heard_step_ticks(envelope.speed);
    let index = wrapped(envelope, usize::from(envelope.start_index) + tick / speed);
    let value = value_at(envelope, index);
    if envelope.flags & PicotronEnvelope::LERP == 0 {
        return value;
    }
    let next = value_at(envelope, wrapped(envelope, index + 1));
    value + (next - value) * assumed_next_value_reached_on_the_next_steps_first_tick(tick, speed)
}

fn wrapped(envelope: &PicotronEnvelope, index: usize) -> usize {
    if assumed_loops(envelope) && index >= usize::from(envelope.loop_end) {
        let loop_start = usize::from(envelope.loop_start);
        let loop_length = usize::from(envelope.loop_end) - loop_start;
        loop_start + (index - loop_start) % loop_length
    } else {
        index
    }
}

fn value_at(envelope: &PicotronEnvelope, index: usize) -> f32 {
    f32::from(envelope.values.get(index).copied().unwrap_or(0))
}
