use super::sfx_instrument::{RebuiltSfxInstruments, rebuilt_slots, restart_copy_of};
use super::translate::CarriedWraps;
use crate::export::{CompiledPattern, CompiledSong};
use crate::picotron_cart::{MusicImage, PATTERN_CHANNELS, PicotronRow, PicotronTrack};
use crate::project::{Project, custom_instrument_of_slot};
use std::collections::BTreeSet;

pub(super) fn carried_restarts(
    song: &CompiledSong,
    image: &MusicImage,
    carried_wraps: &CarriedWraps,
    rebuilt: &RebuiltSfxInstruments,
    project: &Project,
) -> BTreeSet<u8> {
    let mut carried = BTreeSet::new();
    for (index, pattern) in song.patterns.iter().enumerate() {
        let Some(place) = pattern.chain_row else {
            continue;
        };
        let ticks = project.chain_row_ticks(place.song_row, place.entry);
        let next = next_pattern(song, index).map(|next| image.pattern(next));
        let played = image.pattern(index);
        for channel in playing_channels(played.channel_mask) {
            let track_index = usize::from(played.tracks[channel]);
            let track = image.track(track_index);
            let end = TrackEnd::after(&track, ticks);
            if end.wrapped
                && let Some(&slot) = carried_wraps.get(&track_index)
            {
                carried.insert(slot);
            }
            let Some(next) =
                next.filter(|next| playing_channels(next.channel_mask).any(|c| c == channel))
            else {
                continue;
            };
            let first = image.track(usize::from(next.tracks[channel])).rows[0];
            if end.carries_on_into(first)
                && let Some(slot) = rebuilt_slot_of(first.instrument, rebuilt)
            {
                carried.insert(slot);
            }
        }
    }
    carried
}

fn playing_channels(channel_mask: u8) -> impl Iterator<Item = usize> {
    (0..PATTERN_CHANNELS).filter(move |channel| channel_mask & (1 << channel) != 0)
}

fn next_pattern(song: &CompiledSong, index: usize) -> Option<usize> {
    let CompiledPattern { marks, .. } = song.patterns[index];
    if marks.stop {
        None
    } else if marks.loop_back {
        Some(
            (0..=index)
                .rev()
                .find(|&earlier| song.patterns[earlier].marks.loop_start)
                .unwrap_or(0),
        )
    } else {
        Some(index + 1).filter(|&next| next < song.patterns.len())
    }
}

fn rebuilt_slot_of(instrument: u8, rebuilt: &RebuiltSfxInstruments) -> Option<u8> {
    rebuilt_slots(rebuilt).find(|&slot| {
        let own = custom_instrument_of_slot(slot);
        instrument == own || instrument == restart_copy_of(own)
    })
}

fn is_audible(row: PicotronRow) -> bool {
    row.pitch != PicotronRow::EMPTY && row.volume != 0 && row.volume != PicotronRow::EMPTY
}

struct TrackEnd {
    sounding_pitch: Option<u8>,
    written: u8,
    wrapped: bool,
}

impl TrackEnd {
    fn after(track: &PicotronTrack, ticks: u32) -> Self {
        let speed = u32::from(track.speed.max(1));
        let rows_played = ticks.div_ceil(speed) as usize;
        let phrase_loop = (track.loop_start < track.loop_end)
            .then(|| usize::from(track.loop_start)..usize::from(track.loop_end));
        let length = track.played_length();
        let mut end = Self {
            sounding_pitch: None,
            written: PicotronRow::EMPTY,
            wrapped: phrase_loop
                .as_ref()
                .is_some_and(|steps| rows_played > steps.end),
        };
        for played in 0..rows_played {
            let row = match &phrase_loop {
                Some(steps) if played >= steps.end => {
                    steps.start + (played - steps.start) % steps.len()
                }
                _ if played >= length => {
                    end.sounding_pitch = None;
                    continue;
                }
                _ => played,
            };
            let row = track.rows[row];
            end.sounding_pitch = is_audible(row).then_some(row.pitch);
            if row.instrument != PicotronRow::EMPTY {
                end.written = row.instrument;
            }
        }
        end
    }

    fn carries_on_into(&self, first: PicotronRow) -> bool {
        is_audible(first)
            && first.instrument == self.written
            && self.sounding_pitch == Some(first.pitch)
    }
}
