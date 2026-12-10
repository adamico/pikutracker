use super::instruments::{
    BUILT_IN_INSTRUMENTS, built_in_instrument, noise_note_volume, write_exact_wavetables,
};
use super::sfx_instrument::rebuilt_sfx_instrument;
use crate::cart::{CartNote, SFX_NOTES, Sfx};
use crate::export::{CompiledPattern, CompiledSong};
use crate::picotron_cart::{
    MusicImage, PATTERN_CHANNELS, PicotronPattern, PicotronRow, PicotronTrack,
};
use crate::project::custom_instrument_of_slot;
use crate::synth::{FX_DROP, INST_NOISE};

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
const RESTART_COPIES_AFTER: u8 = 8;

pub(super) const fn restart_copy_of(instrument: u8) -> u8 {
    instrument + RESTART_COPIES_AFTER
}

pub fn music_image(song: &CompiledSong) -> MusicImage {
    let mut image = MusicImage::blank();
    write_exact_wavetables(&mut image);
    for (slot, instrument) in BUILT_IN_INSTRUMENTS.iter().enumerate() {
        image.set_instrument(slot, &built_in_instrument(instrument));
    }
    let rebuilt: Vec<u8> = song
        .instruments
        .iter()
        .filter(|(_, sfx)| rebuilt_sfx_instrument(Sfx::new(sfx)).is_some())
        .map(|(&slot, _)| slot)
        .collect();
    for (index, sfx) in song.sfx.iter().enumerate() {
        image.set_track(index, &track(Sfx::new(&sfx.bytes), &rebuilt));
    }
    for (index, pattern) in song.patterns.iter().enumerate() {
        image.set_pattern(index, picotron_pattern(pattern));
    }
    image
}

fn track(sfx: Sfx<'_>, rebuilt: &[u8]) -> PicotronTrack {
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
    let mut restart_copies = RestartCopies::default();
    for (index, row) in track.rows.iter_mut().take(length).enumerate() {
        let note = note(index);
        *row = picotron_row(note);
        if note.custom && rebuilt.contains(&note.instrument) {
            row.instrument = restart_copies.instrument_for(note, row.instrument);
        }
        restart_copies.played(note, row.instrument);
    }
    track
}

#[derive(Default)]
struct RestartCopies {
    sounding: Option<CartNote>,
    written: u8,
}

impl RestartCopies {
    fn instrument_for(&self, note: CartNote, instrument: u8) -> u8 {
        let Some(sounding) = self.sounding.filter(|sounding| {
            sounding.custom && sounding.instrument == note.instrument && note.volume > 0
        }) else {
            return instrument;
        };
        match (note.effect, sounding.pitch == note.pitch) {
            (FX_DROP, true) if self.written == instrument => restart_copy_of(instrument),
            (FX_DROP, true) => instrument,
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
        parameter: 0,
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
