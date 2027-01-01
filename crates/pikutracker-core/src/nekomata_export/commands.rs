const GLIDE_JOINING_TWO_NOTES: u32 = 1;
const ARPEGGIO_UP_AND_DOWN: u8 = 2;

pub(super) const HOP_STOP: usize = 0xFF;

pub(super) fn glide(ticks: u32) -> String {
    format!("PSL{ticks:02X}")
}

pub(super) fn joined() -> String {
    glide(GLIDE_JOINING_TWO_NOTES)
}

pub(super) fn bend(sixteenths_of_a_semitone_per_tick: i8) -> String {
    format!("PBN{:02X}", sixteenths_of_a_semitone_per_tick as u8)
}

pub(super) fn vibrato(rate: u8, depth: u8) -> String {
    format!("PVB{rate:X}{depth:X}")
}

pub(super) fn arpeggio(intervals: u8) -> String {
    format!("ARP{intervals:02X}")
}

pub(super) fn arpeggio_rate(ticks_per_pitch: u8) -> String {
    format!("ARC{ARPEGGIO_UP_AND_DOWN:X}{ticks_per_pitch:X}")
}

pub(super) fn release_after(ticks: u32) -> String {
    format!("OFF{ticks:02X}")
}

pub(super) fn delay(ticks: u32) -> String {
    format!("DEL{ticks:02X}")
}

pub(super) fn start_inside_the_sample(place: u8) -> String {
    format!("STA{place:02X}")
}

pub(super) fn hop(step: usize) -> String {
    format!("HOP{step:02X}")
}
