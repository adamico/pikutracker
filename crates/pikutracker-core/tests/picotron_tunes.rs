mod picotron_support;
mod support;

use picotron_support::{
    CART_NAME, PICOTUNES, exported, mark, music_image, new_picotron_cart, note, picotron_export,
    project_playing, with_target,
};
use pikutracker_core::cart::Cart;
use pikutracker_core::cart_import::import;
use pikutracker_core::picotron_cart::{MusicImage, PicotronCart, PicotronRow};
use pikutracker_core::project::{Project, SongRowMarks, Tune};
use support::status_line;

const STOP: SongRowMarks = SongRowMarks {
    loop_start: false,
    loop_back: false,
    stop: true,
};
const LOOP_START: SongRowMarks = SongRowMarks {
    loop_start: true,
    loop_back: false,
    stop: false,
};
const LOOP_BACK: SongRowMarks = SongRowMarks {
    loop_start: false,
    loop_back: true,
    stop: false,
};

fn music_files(cart: &[u8]) -> Vec<String> {
    PicotronCart::read(cart)
        .unwrap()
        .sections()
        .iter()
        .map(|section| section.path().to_owned())
        .filter(|path| path.starts_with("sfx/") && path.ends_with(".sfx"))
        .collect()
}

fn first_pitches(image: &MusicImage) -> Vec<u8> {
    (0..)
        .map(|index| image.pattern(index))
        .take_while(|pattern| pattern.channel_mask != 0)
        .map(|pattern| image.track(usize::from(pattern.tracks[0])).rows[0].pitch)
        .collect()
}

fn five_phrases_on_six_rows() -> Project {
    project_playing(
        &[
            (0, &[note(12, 0, 5)]),
            (1, &[note(13, 0, 5)]),
            (2, &[note(14, 0, 5)]),
            (3, &[note(15, 0, 5)]),
            (4, &[note(16, 0, 5)]),
        ],
        &[
            [Some(0), None, None, None],
            [Some(1), None, None, None],
            [Some(2), None, None, None],
            [None, None, None, None],
            [Some(3), None, None, None],
            [Some(4), None, None, None],
        ],
    )
}

#[test]
fn a_stop_and_an_empty_song_row_split_the_song_into_three_tunes() {
    let mut project = five_phrases_on_six_rows();
    mark(&mut project, 0, STOP);

    let mut app = with_target(project, CART_NAME);
    let cart = picotron_export(&mut app, &new_picotron_cart());

    assert_eq!(music_files(&cart), ["sfx/1.sfx", "sfx/2.sfx", "sfx/3.sfx"]);
    assert_eq!(first_pitches(&music_image(&cart, "sfx/1.sfx")), [36]);
    assert_eq!(first_pitches(&music_image(&cart, "sfx/2.sfx")), [37, 38]);
    assert_eq!(first_pitches(&music_image(&cart, "sfx/3.sfx")), [39, 40]);
    assert!(status_line(&app).starts_with("EXPORTED TO MUSIC.P64: 3 FILES."));
}

#[test]
fn a_loop_back_ends_its_tune_and_the_next_row_starts_another() {
    let mut project = five_phrases_on_six_rows();
    mark(&mut project, 1, LOOP_START);
    mark(&mut project, 2, LOOP_BACK);
    project.set_song_cell(3, 0, Some(pikutracker_core::project::ChainId::new(0)));

    let cart = exported(project);

    assert_eq!(music_files(&cart), ["sfx/1.sfx", "sfx/2.sfx"]);
    assert_eq!(
        first_pitches(&music_image(&cart, "sfx/1.sfx")),
        [36, 37, 38]
    );
    assert_eq!(
        first_pitches(&music_image(&cart, "sfx/2.sfx")),
        [36, 39, 40]
    );
}

#[test]
fn a_loop_back_before_its_own_tune_makes_the_whole_song_one_tune() {
    let mut project = five_phrases_on_six_rows();
    mark(&mut project, 0, STOP);
    mark(&mut project, 1, LOOP_START);
    mark(&mut project, 5, LOOP_BACK);

    let cart = exported(project);

    assert_eq!(music_files(&cart), ["sfx/1.sfx"]);
    let image = music_image(&cart, "sfx/1.sfx");
    assert_eq!(first_pitches(&image), [36, 37, 38]);
    assert_eq!(image.pattern(3).channel_mask, 0);
    let later: Vec<u8> = (4..6)
        .map(|index| {
            image
                .track(usize::from(image.pattern(index).tracks[0]))
                .rows[0]
                .pitch
        })
        .collect();
    assert_eq!(later, [39, 40]);
}

#[test]
fn tunes_are_found_from_the_marks_and_the_empty_song_rows() {
    let mut project = five_phrases_on_six_rows();
    mark(&mut project, 1, STOP);

    let rows: Vec<_> = project.tunes().iter().map(|tune| tune.rows()).collect();

    assert_eq!(rows, [0..=1, 2..=2, 4..=5]);
    assert_eq!(project.tune_at(5).map(Tune::first_row), Some(4));
    assert_eq!(project.tune_at(3), None);
    assert_eq!(Project::new().tunes(), []);
}

const DEMENTED_MARIO: &str = "sfx/1_demented_mario.sfx";
const SOUNDING_CHANNELS: usize = 4;

#[derive(Debug, PartialEq, Eq)]
struct Timeline {
    onsets: [Vec<(usize, u8)>; SOUNDING_CHANNELS],
    ticks: usize,
}

fn is_set(byte: u8) -> bool {
    byte != PicotronRow::EMPTY
}

fn timeline(image: &MusicImage) -> Timeline {
    let mut onsets: [Vec<(usize, u8)>; SOUNDING_CHANNELS] = Default::default();
    let mut sounding: [Option<u8>; SOUNDING_CHANNELS] = [None; SOUNDING_CHANNELS];
    let mut start = 0;
    for pattern in (0..)
        .map(|index| image.pattern(index))
        .take_while(|pattern| pattern.channel_mask != 0)
    {
        let mut length = 0;
        for (channel, channel_onsets) in onsets.iter_mut().enumerate() {
            if pattern.channel_mask & (1 << channel) == 0 {
                sounding[channel] = None;
                continue;
            }
            let track = image.track(usize::from(pattern.tracks[channel]));
            let speed = usize::from(track.speed);
            if length == 0 {
                length = usize::from(track.length) * speed;
            }
            for (index, row) in track.rows[..usize::from(track.length)].iter().enumerate() {
                let plays = is_set(row.volume) && row.volume > 0;
                let held = plays && (!is_set(row.pitch) || sounding[channel] == Some(row.pitch));
                if plays && !held && is_set(row.pitch) {
                    channel_onsets.push((start + index * speed, row.pitch));
                }
                if !plays {
                    sounding[channel] = None;
                } else if is_set(row.pitch) {
                    sounding[channel] = Some(row.pitch);
                }
            }
        }
        start += length;
    }
    Timeline {
        onsets,
        ticks: start,
    }
}

fn picotunes_vol_1() -> Project {
    let png = include_bytes!("fixtures/picotron/picotunes_vol_1.p8.png");
    import(&Cart::read(png).unwrap(), "picotunes_vol_1.p8.png").project
}

#[test]
fn the_first_tune_of_picotunes_vol_1_keeps_the_hand_conversions_note_timeline() {
    let cart = exported(picotunes_vol_1());

    let ours = timeline(&music_image(&cart, "sfx/1.sfx"));
    let hand = timeline(&music_image(PICOTUNES, DEMENTED_MARIO));

    assert_eq!(hand.ticks, 2880);
    assert_eq!(ours, hand);
}
