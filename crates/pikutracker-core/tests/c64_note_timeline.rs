mod c64_support;
mod picotron_support;
mod support;

use c64_support::{GoatSong, KEYOFF, REST, TEMPO, THIS_VOICE_ONLY, VOICES, exported_song};
use picotron_support::{
    PICOTUNES, is_set, music_image, played_rows, playing_patterns, playing_tracks, plays,
};
use pikutracker_core::cart::Cart;
use pikutracker_core::cart_import::import;
use pikutracker_core::picotron_cart::MusicImage;
use pikutracker_core::project::Project;

const DEMENTED_MARIO: &str = "sfx/1_demented_mario.sfx";
const FIRST_NOTE: u8 = 0x60;

#[derive(Debug, PartialEq, Eq)]
struct Timeline {
    onsets: [Vec<(u32, u8)>; VOICES],
    ticks: u32,
}

fn goattracker_timeline(song: &GoatSong, subtune: usize) -> Timeline {
    let mut onsets: [Vec<(u32, u8)>; VOICES] = Default::default();
    let mut voice_ticks = [0; VOICES];
    for (voice, voice_onsets) in onsets.iter_mut().enumerate() {
        let orderlist = &song.subtunes[subtune][voice];
        let holds_at_its_end = usize::from(orderlist.restart) == orderlist.entries.len() - 1;
        let steps = orderlist.entries.len() - usize::from(holds_at_its_end);
        let (mut tempo, mut tick, mut sounding) = (0, 0, None);
        for rows in &song.voice_patterns(subtune, voice)[..steps] {
            for row in *rows {
                if row.command == TEMPO {
                    tempo = u32::from(row.data & !THIS_VOICE_ONLY);
                }
                match row.note {
                    REST => {}
                    KEYOFF => sounding = None,
                    note => {
                        let pitch = note - FIRST_NOTE;
                        if sounding != Some(pitch) {
                            voice_onsets.push((tick, pitch));
                        }
                        sounding = Some(pitch);
                    }
                }
                tick += tempo;
            }
        }
        voice_ticks[voice] = tick;
    }
    assert!(
        voice_ticks.iter().all(|ticks| *ticks == voice_ticks[0]),
        "{voice_ticks:?}"
    );
    Timeline {
        onsets,
        ticks: voice_ticks[0],
    }
}

fn hand_timeline(image: &MusicImage) -> Timeline {
    let mut onsets: [Vec<(u32, u8)>; VOICES] = Default::default();
    let mut sounding: [Option<u8>; VOICES] = [None; VOICES];
    let mut start = 0;
    for pattern in playing_patterns(image) {
        let tracks = playing_tracks(image, pattern);
        let length = tracks
            .iter()
            .flatten()
            .next()
            .map_or(0, |track| track.played_length() * usize::from(track.speed));
        for (channel, channel_onsets) in onsets.iter_mut().enumerate() {
            let Some(track) = &tracks[channel] else {
                sounding[channel] = None;
                continue;
            };
            let speed = usize::from(track.speed);
            for (index, row) in played_rows(track).iter().enumerate() {
                let audible = plays(row) && is_set(row.pitch);
                if audible && sounding[channel] != Some(row.pitch) {
                    channel_onsets.push(((start + index * speed) as u32, row.pitch));
                }
                sounding[channel] = audible.then_some(row.pitch);
            }
        }
        start += length;
    }
    Timeline {
        onsets,
        ticks: start as u32,
    }
}

fn picotunes_vol_1() -> Project {
    let png = include_bytes!("fixtures/picotron/picotunes_vol_1.p8.png");
    import(&Cart::read(png).unwrap(), "picotunes_vol_1.p8.png").project
}

#[test]
fn the_first_tune_of_picotunes_vol_1_keeps_the_hand_conversions_note_timeline_on_voices_1_to_3() {
    let song = exported_song(picotunes_vol_1());

    let ours = goattracker_timeline(&song, 0);
    let hand = hand_timeline(&music_image(PICOTUNES, DEMENTED_MARIO));

    assert_eq!(hand.ticks, 2880);
    assert_eq!(ours, hand);
}
