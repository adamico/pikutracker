use super::instruments::{
    BUILT_IN_INSTRUMENTS, built_in_instrument, noise_note_volume, write_exact_wavetables,
};
use crate::cart::{CartNote, SFX_NOTES, Sfx};
use crate::export::{CompiledPattern, CompiledSong};
use crate::picotron_cart::{
    MusicImage, PATTERN_CHANNELS, PicotronPattern, PicotronRow, PicotronTrack,
};
use crate::project::custom_instrument_of_slot;

const PITCH_OFFSET: u8 = 24;
const VOLUME_SCALE: u8 = 8;
const NOISE: u8 = 6;
const SILENT: CartNote = CartNote {
    pitch: 0,
    instrument: 0,
    volume: 0,
    effect: 0,
    custom: false,
};
const EFFECT_LETTERS: [u8; 8] = [0, b's', b'v', b'-', b'<', b'>', b'a', b'b'];

pub fn music_image(song: &CompiledSong) -> MusicImage {
    let mut image = MusicImage::blank();
    write_exact_wavetables(&mut image);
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
    let phrase_loop = (sfx.loop_start() < sfx.loop_end())
        .then(|| usize::from(sfx.loop_start())..usize::from(sfx.loop_end()));
    let length = phrase_loop
        .as_ref()
        .map_or_else(|| sfx.played_length(), |steps| steps.end);
    let note = |index: usize| {
        if index < SFX_NOTES {
            sfx.note(index)
        } else {
            SILENT
        }
    };
    let mut track = PicotronTrack::new(sfx.speed());
    (track.loop_start, track.loop_end) = match &phrase_loop {
        Some(steps) => (steps.start as u8, steps.end as u8),
        None => (length as u8, 0),
    };
    for (index, row) in track.rows.iter_mut().take(length).enumerate() {
        let wrap = phrase_loop
            .as_ref()
            .filter(|steps| steps.start == index)
            .map(|steps| steps.end - 1);
        let previous = index.checked_sub(1).into_iter().chain(wrap);
        let mut previous = previous.map(note).peekable();
        let held = previous.peek().is_some() && previous.all(|before| holds(before, note(index)));
        *row = picotron_row(note(index), held);
    }
    track
}

fn holds(previous: CartNote, note: CartNote) -> bool {
    previous.volume > 0
        && (previous.pitch, previous.instrument, previous.custom)
            == (note.pitch, note.instrument, note.custom)
}

fn picotron_row(note: CartNote, held: bool) -> PicotronRow {
    if note.volume == 0 {
        return PicotronRow {
            volume: 0,
            ..PicotronRow::BLANK
        };
    }
    let (pitch, instrument) = if held {
        (PicotronRow::EMPTY, PicotronRow::EMPTY)
    } else {
        let instrument = if note.custom {
            custom_instrument_of_slot(note.instrument)
        } else {
            note.instrument
        };
        (note.pitch + PITCH_OFFSET, instrument)
    };
    PicotronRow {
        pitch,
        instrument,
        volume: volume(note),
        effect: EFFECT_LETTERS[usize::from(note.effect)],
        parameter: 0,
    }
}

fn volume(note: CartNote) -> u8 {
    let volume = note.volume * VOLUME_SCALE;
    if note.instrument == NOISE && !note.custom {
        noise_note_volume(volume, note.pitch)
    } else {
        volume
    }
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
    let marks = pattern.marks;
    let flow = [
        (marks.loop_start, PicotronPattern::LOOP_START),
        (marks.loop_back, PicotronPattern::LOOP_BACK),
        (marks.stop, PicotronPattern::STOP),
    ]
    .into_iter()
    .filter(|(marked, _)| *marked)
    .fold(0, |flow, (_, bit)| flow | bit);
    PicotronPattern::new(tracks, flow, channel_mask)
}
