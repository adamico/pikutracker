use pikutracker_core::picotron_cart::PicotronEnvelope;

pub const ENVELOPE_FULL_SCALE: f32 = 255.0;
const WAVE_POSITIONS: f32 = 256.0;

pub fn quantized(semitones: f32) -> f32 {
    semitones.round()
}

pub fn mapped_onto_range(level: f32, range_start: f32, value: f32) -> f32 {
    range_start + level * (value - range_start)
}

pub fn entry(wave: f32, entries: u8) -> usize {
    (wave * f32::from(entries) / WAVE_POSITIONS).floor() as usize
}

pub fn scaled_by_its_parents_volume(volume: f32, parent_volume: f32, parent_full: f32) -> f32 {
    volume * parent_volume / parent_full
}

pub fn loops(envelope: &PicotronEnvelope) -> bool {
    envelope.loop_start < envelope.loop_end
}

pub fn next_value_reached_on_its_first_tick(tick: usize, speed: usize) -> f32 {
    (tick % speed) as f32 / speed as f32
}
