mod midi_support;
mod support;

use midi_support::{Song, TICKS_PER_STEP};
use pikutracker_core::app::layout::{Area, Layout, Orientation, WindowFit};
use pikutracker_core::app::{Action, App};
use pikutracker_core::project::{ChainEntry, ChainId, PhraseId, Project, Step};
use pikutracker_core::screen::frame::FrameSize;
use pikutracker_core::screen::grid::Grid;
use std::collections::BTreeSet;
use support::{M8_STYLE, PC_TRACKER, apply, launched, one_phrase_in_the_song};

const NARROWEST: (usize, usize) = (60, 70);
const SHORTEST: (usize, usize) = (78, 62);
const SMALLEST: [(usize, usize); 2] = [NARROWEST, SHORTEST];
const QUARTER_LENGTH: i32 = 8;

fn portrait((columns, rows): (usize, usize)) -> Layout {
    Layout::portrait(columns, rows)
}

fn text(grid: &Grid, area: Area) -> Vec<String> {
    (area.row..area.row + area.rows)
        .map(|row| {
            let line: String = (area.column..area.column + area.width)
                .map(|column| grid.cell(column, row).ch)
                .collect();
            line.trim_end().to_owned()
        })
        .collect()
}

fn words(grid: &Grid, area: Area) -> BTreeSet<String> {
    text(grid, area)
        .iter()
        .flat_map(|line| line.split_whitespace().map(str::to_owned))
        .collect()
}

fn four_track_project() -> Project {
    let mut project = Project::new();
    for track in 0..4u8 {
        let phrase = PhraseId::new(track);
        project.phrase_mut(phrase).set_length(QUARTER_LENGTH);
        for index in 0..QUARTER_LENGTH as usize {
            *project.phrase_mut(phrase).step_mut(index) =
                Step::new(12 + 6 * track + index as u8, track, 5, 0).unwrap();
        }
        let chain = ChainId::new(track);
        *project.chain_mut(chain).entry_mut(0) = Some(ChainEntry::new(phrase));
        project.set_song_cell(0, usize::from(track), Some(chain));
    }
    project
}

#[test]
fn a_window_taller_than_wide_gets_the_portrait_layout() {
    let decided = [
        (1920, 1080, Orientation::Landscape),
        (1000, 1000, Orientation::Landscape),
        (1000, 1001, Orientation::Portrait),
        (1080, 1920, Orientation::Portrait),
    ];

    for (width, height, orientation) in decided {
        let layout = WindowFit::of(width, height).layout;
        assert_eq!(layout.orientation, orientation, "{width}x{height}");
    }
}

#[test]
fn a_portrait_layout_fills_the_window_at_the_largest_scale_that_holds_it() {
    let decided = [
        (1080, 1920, 3, (60, 80)),
        (1200, 1920, 3, (66, 80)),
        (1440, 2560, 4, (60, 80)),
        (943, 1030, 2, (78, 64)),
        (1270, 1400, 2, (105, 87)),
        (500, 600, 1, (83, 75)),
        (300, 400, 1, (60, 70)),
        (0, 1, 1, (60, 70)),
    ];

    for (width, height, scale, cells) in decided {
        let fit = WindowFit::of(width, height);
        let layout = fit.layout;
        assert_eq!(
            (fit.scale, (layout.columns, layout.rows)),
            (scale, cells),
            "{width}x{height}"
        );
    }
}

#[test]
fn every_portrait_window_large_enough_holds_its_whole_frame() {
    for height in (560..2600).step_by(37) {
        for width in (360..height).step_by(41) {
            let fit = WindowFit::of(width, height);
            let FrameSize {
                width: frame_width,
                height: frame_height,
            } = fit.layout.frame_size();
            assert!(
                frame_width * fit.scale <= width && frame_height * fit.scale <= height,
                "{width}x{height}: {fit:?}"
            );
        }
    }
}

#[test]
fn the_multitrack_sits_below_the_panes_and_shows_all_four_tracks() {
    let app = App::with_project(four_track_project());

    for cells in SMALLEST {
        let layout = portrait(cells);
        let grid = app.grid_in(&layout);
        assert_eq!(text(&grid, layout.phrase)[0], "PHRASE 00");
        assert_eq!(text(&grid, layout.chain)[0], "CHAIN 00");
        assert_eq!(text(&grid, layout.song)[0], "SONG");
        let multitrack = text(&grid, layout.right_slot);
        assert_eq!(multitrack[0], "MULTITRACK  ROW 00");
        assert_eq!(
            multitrack[1],
            "    TRACK 1     TRACK 2     TRACK 3     TRACK 4"
        );
        assert_eq!(
            multitrack[2],
            "00  C-1 0 5 0   F#1 1 5 0   C-2 2 5 0   F#2 3 5 0"
        );
        assert!(layout.right_slot.row > layout.phrase.row + layout.phrase.rows);
    }
}

#[test]
fn the_phrase_pane_keeps_all_32_steps() {
    let layout = portrait(NARROWEST);
    let phrase = text(&App::new().grid_in(&layout), layout.phrase);

    assert!(phrase[37].starts_with("1F"), "{phrase:#?}");
}

#[test]
fn help_lists_every_key_that_it_lists_in_landscape() {
    let places: [&[Action]; 5] = [
        &[],
        &[Action::FocusPrevious],
        &[Action::FocusPrevious, Action::FocusPrevious],
        &[Action::ToggleCart],
        &[Action::ToggleLog],
    ];
    for config in [PC_TRACKER, M8_STYLE] {
        for place in places {
            let mut app = launched(App::with_project(one_phrase_in_the_song()), config);
            apply(&mut app, place);
            app.apply(Action::ToggleHelp);
            let over_the_panes = !place.is_empty() && place[0] != Action::FocusPrevious;
            let help = |layout: &Layout| {
                let area = if over_the_panes {
                    layout.panes
                } else {
                    layout.right_slot
                };
                let grid = app.grid_in(layout);
                assert_eq!(text(&grid, area)[0], "HELP");
                words(&grid, area)
                    .iter()
                    .flat_map(|word| word.split('/').map(str::to_owned))
                    .collect::<BTreeSet<_>>()
            };
            let expected = help(&Layout::LANDSCAPE);
            for cells in SMALLEST {
                assert_eq!(
                    help(&portrait(cells)),
                    expected,
                    "{config} {place:?} {cells:?}"
                );
            }
        }
    }
}

#[test]
fn the_cart_view_puts_its_checks_beside_the_slot_maps() {
    let mut app = App::with_project(four_track_project());
    app.apply(Action::ToggleCart);
    let layout = portrait(SHORTEST);

    let cart = text(&app.grid_in(&layout), layout.right_slot);

    assert!(cart[0].starts_with("CART"), "{cart:#?}");
    assert!(cart[0].contains("ERR NO TARGET CART"), "{cart:#?}");
    assert!(cart[17].starts_with("3 ...."), "{cart:#?}");
}

fn midi_import_with_every_kind_of_voice() -> App {
    let mut song = Song::new().note(0, TICKS_PER_STEP, 10, 36, 127);
    for channel in 1..=6 {
        song = song.note(0, TICKS_PER_STEP, channel, 60 + channel, 127);
        song = song.note(0, TICKS_PER_STEP, channel, 60 + channel, 90);
    }
    let mut app = App::new();
    app.start_midi_import("song.mid", &song.bytes());
    app
}

#[test]
fn midi_import_shows_the_same_words_on_every_page_as_in_landscape() {
    let mut app = midi_import_with_every_kind_of_voice();
    for page in 1..=4 {
        for cells in SMALLEST {
            let everything = |layout: &Layout| {
                let whole_screen = Area {
                    column: 0,
                    row: 0,
                    width: layout.columns,
                    rows: layout.rows,
                };
                words(&app.grid_in(layout), whole_screen)
            };
            assert_eq!(
                everything(&portrait(cells)),
                everything(&Layout::LANDSCAPE),
                "page {page} {cells:?}"
            );
        }
        app.apply(Action::Confirm);
    }
}

#[test]
fn a_status_line_too_long_for_the_width_takes_more_rows() {
    let app = midi_import_with_every_kind_of_voice();
    let landscape = app.grid().text_dump().lines().last().unwrap().to_owned();
    let layout = portrait(NARROWEST);
    assert!(landscape.len() > layout.columns, "{landscape}");

    let dump = app.grid_in(&layout).text_dump();
    let last_two: Vec<&str> = dump.lines().skip(layout.rows - 2).collect();

    let shown: Vec<&str> = last_two
        .iter()
        .flat_map(|line| line.split_whitespace())
        .collect();
    let expected: Vec<&str> = landscape.split_whitespace().collect();
    assert_eq!(shown, expected);
}
