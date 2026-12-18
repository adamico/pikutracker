use super::instruments::{
    BUILT_IN_INSTRUMENTS, built_in_instrument, noise_note_volume, write_exact_wavetables,
};
use super::sfx_instrument::{RebuiltSfxInstruments, rebuilt_slots, restart_copy_of};
use crate::cart::{CartNote, SFX_BYTES, SFX_NOTES, Sfx};
use crate::export::{CompiledLoosePhrases, CompiledPattern, CompiledSong};
use crate::picotron_cart::{
    MusicImage, PATTERN_CHANNELS, PicotronPattern, PicotronRow, PicotronTrack,
};
use crate::project::custom_instrument_of_slot;
use crate::synth::{FX_DROP, INST_NOISE};
use std::collections::BTreeMap;

const PITCH_OFFSET: u8 = 24;
pub(super) const VOLUME_SCALE: u8 = 8;
const SILENT: CartNote = CartNote {
    pitch: 0,
    instrument: 0,
    volume: 0,
    effect: 0,
    custom: false,
};
const EFFECT_LETTERS: [u8; 8] = [0, b's', b'v', b'-', b'<', b'>', b'a', b'b'];
const DROP_PARAMETER: u8 = 0x80;
pub(super) type CarriedWraps = BTreeMap<usize, u8>;

pub(super) fn music_image(
    song: &CompiledSong,
    rebuilt: &RebuiltSfxInstruments,
) -> (MusicImage, CarriedWraps) {
    let tracks = song
        .sfx
        .iter()
        .enumerate()
        .map(|(index, sfx)| (index, &sfx.bytes));
    let (mut image, carried_wraps) = image_of_tracks(tracks, rebuilt);
    for (index, pattern) in song.patterns.iter().enumerate() {
        image.set_pattern(index, picotron_pattern(pattern));
    }
    (image, carried_wraps)
}

pub(super) fn loose_phrases_image(
    loose: &CompiledLoosePhrases,
    rebuilt: &RebuiltSfxInstruments,
) -> (MusicImage, CarriedWraps) {
    let tracks = loose
        .sfx
        .iter()
        .map(|(phrase, bytes)| (usize::from(phrase.number()), bytes));
    image_of_tracks(tracks, rebuilt)
}

fn image_of_tracks<'a>(
    tracks: impl Iterator<Item = (usize, &'a [u8; SFX_BYTES])>,
    rebuilt: &RebuiltSfxInstruments,
) -> (MusicImage, CarriedWraps) {
    let mut image = MusicImage::blank();
    write_exact_wavetables(&mut image);
    for (slot, instrument) in BUILT_IN_INSTRUMENTS.iter().enumerate() {
        image.set_instrument(slot, &built_in_instrument(instrument));
    }
    let rebuilt: Vec<u8> = rebuilt_slots(rebuilt).collect();
    let mut carried_wraps = CarriedWraps::new();
    for (index, bytes) in tracks {
        let (track, carried_wrap) = track(Sfx::new(bytes), &rebuilt);
        image.set_track(index, &track);
        if let Some(slot) = carried_wrap {
            carried_wraps.insert(index, slot);
        }
    }
    (image, carried_wraps)
}

fn track(sfx: Sfx<'_>, rebuilt: &[u8]) -> (PicotronTrack, Option<u8>) {
    let phrase_loop = (sfx.loop_start() < sfx.loop_end())
        .then(|| usize::from(sfx.loop_start())..usize::from(sfx.loop_end()));
    let length = phrase_loop
        .as_ref()
        .map_or_else(|| sfx.played_length(), |steps| steps.end);
    let notes: Vec<CartNote> = (0..length)
        .map(|index| {
            if index < SFX_NOTES {
                sfx.note(index)
            } else {
                SILENT
            }
        })
        .collect();
    let mut track = PicotronTrack::new(sfx.speed());
    (track.loop_start, track.loop_end) = match &phrase_loop {
        Some(steps) => (steps.start as u8, steps.end as u8),
        None => (length as u8, 0),
    };
    let mut written = WrittenRows::of(&notes, rebuilt, None);
    let mut carried_wrap = None;
    if let Some(first) = phrase_loop.map(|steps| steps.start)
        && written.carries_on_at_wrap(&notes, first, rebuilt)
    {
        let moved = (written.rows[first].instrument != PicotronRow::EMPTY)
            .then(|| written.free_rows.iter().rev().find(|&&row| row > first))
            .flatten();
        match moved {
            Some(&row) => written = WrittenRows::of(&notes, rebuilt, Some(row)),
            None => carried_wrap = Some(notes[first].instrument),
        }
    }
    track.rows[..length].copy_from_slice(&written.rows);
    (track, carried_wrap)
}

fn is_rebuilt(note: CartNote, rebuilt: &[u8]) -> bool {
    note.custom && rebuilt.contains(&note.instrument)
}

struct WrittenRows {
    rows: Vec<PicotronRow>,
    free_rows: Vec<usize>,
    end: RestartCopies,
}

impl WrittenRows {
    fn of(notes: &[CartNote], rebuilt: &[u8], moved_to_other_copy: Option<usize>) -> Self {
        let mut copies = RestartCopies::default();
        let mut free_rows = Vec::new();
        let mut rows = Vec::with_capacity(notes.len());
        for (index, &note) in notes.iter().enumerate() {
            let mut row = picotron_row(note);
            if is_rebuilt(note, rebuilt) {
                if copies.restarts_on_either_copy(note) {
                    free_rows.push(index);
                }
                let own = row.instrument;
                row.instrument = copies.instrument_for(note, own);
                if moved_to_other_copy == Some(index) {
                    row.instrument = other_copy(row.instrument, own);
                }
            }
            copies.played(note, row.instrument);
            rows.push(row);
        }
        Self {
            rows,
            free_rows,
            end: copies,
        }
    }

    fn carries_on_at_wrap(&self, notes: &[CartNote], first: usize, rebuilt: &[u8]) -> bool {
        let note = notes[first];
        let written = self.rows[first].instrument;
        is_rebuilt(note, rebuilt)
            && note.volume > 0
            && (written == PicotronRow::EMPTY
                || self.end.written == written
                    && self
                        .end
                        .sounding
                        .is_some_and(|sounding| sounding.pitch == note.pitch))
    }
}

const fn other_copy(written: u8, own: u8) -> u8 {
    if written == own {
        restart_copy_of(own)
    } else {
        own
    }
}

#[derive(Default)]
struct RestartCopies {
    sounding: Option<CartNote>,
    written: u8,
}

impl RestartCopies {
    fn sounding_on(&self, note: CartNote) -> Option<CartNote> {
        self.sounding.filter(|sounding| {
            sounding.custom && sounding.instrument == note.instrument && note.volume > 0
        })
    }

    fn restarts_on_either_copy(&self, note: CartNote) -> bool {
        note.volume > 0
            && self
                .sounding_on(note)
                .is_none_or(|sounding| sounding.pitch != note.pitch && note.effect != FX_DROP)
    }

    fn instrument_for(&self, note: CartNote, instrument: u8) -> u8 {
        let Some(sounding) = self.sounding_on(note) else {
            return instrument;
        };
        match (note.effect, sounding.pitch == note.pitch) {
            (FX_DROP, true) => other_copy(self.written, instrument),
            (FX_DROP, false) => PicotronRow::EMPTY,
            _ => self.written,
        }
    }

    fn played(&mut self, note: CartNote, written: u8) {
        self.sounding = (note.volume > 0).then_some(note);
        if written != PicotronRow::EMPTY {
            self.written = written;
        }
    }
}

fn picotron_row(note: CartNote) -> PicotronRow {
    if note.volume == 0 {
        return PicotronRow {
            volume: 0,
            ..PicotronRow::BLANK
        };
    }
    let instrument = if note.custom {
        custom_instrument_of_slot(note.instrument)
    } else {
        note.instrument
    };
    PicotronRow {
        pitch: note.pitch + PITCH_OFFSET,
        instrument,
        volume: volume(note),
        effect: EFFECT_LETTERS[usize::from(note.effect)],
        parameter: if note.effect == FX_DROP {
            DROP_PARAMETER
        } else {
            0
        },
    }
}

fn volume(note: CartNote) -> u8 {
    let volume = note.volume * VOLUME_SCALE;
    if note.instrument == INST_NOISE && !note.custom {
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
