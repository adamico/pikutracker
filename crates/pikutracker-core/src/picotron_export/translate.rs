use super::instruments::{BUILT_IN_INSTRUMENTS, built_in_instrument};
use crate::cart::Sfx;
use crate::export::{CompiledPattern, CompiledSong};
use crate::picotron_cart::{
    MusicImage, PATTERN_CHANNELS, PicotronPattern, PicotronRow, PicotronTrack,
};
use crate::project::custom_instrument_of_slot;

const PITCH_OFFSET: u8 = 24;
const VOLUME_SCALE: u8 = 8;

pub fn music_image(song: &CompiledSong) -> MusicImage {
    let mut image = MusicImage::blank();
    for (slot, instrument) in BUILT_IN_INSTRUMENTS.iter().enumerate() {
        image.set_instrument(slot, &built_in_instrument(instrument));
    }
    for (index, sfx) in song.sfx.iter().enumerate() {
        image.set_track(index, &track(Sfx::new(&sfx.bytes)));
    }
    for (index, pattern) in song.patterns.iter().enumerate() {
        image.set_pattern(index, picotron_pattern(pattern));
    }
    image
}

fn track(sfx: Sfx<'_>) -> PicotronTrack {
    let length = sfx.played_length();
    let mut track = PicotronTrack::new(length as u16, sfx.speed());
    for (index, row) in track.rows.iter_mut().take(length).enumerate() {
        let note = sfx.note(index);
        *row = PicotronRow {
            pitch: note.pitch + PITCH_OFFSET,
            instrument: if note.custom {
                custom_instrument_of_slot(note.instrument)
            } else {
                note.instrument
            },
            volume: note.volume * VOLUME_SCALE,
            effect: 0,
            parameter: 0,
        };
    }
    track
}

fn picotron_pattern(pattern: &CompiledPattern) -> PicotronPattern {
    let mut tracks = [0; PATTERN_CHANNELS];
    let mut channel_mask = 0;
    for (channel, sfx) in pattern.sfx.iter().enumerate() {
        if let Some(sfx) = sfx {
            tracks[channel] = *sfx as u8;
            channel_mask |= 1 << channel;
        }
    }
    PicotronPattern::new(tracks, 0, channel_mask)
}
