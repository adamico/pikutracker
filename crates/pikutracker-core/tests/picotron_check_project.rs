mod picotron_support;
mod support;

use picotron_support::{
    exported_into_a_new_picotron_cart, music_files, music_image, played_rows, playing_patterns,
    playing_tracks, plays,
};
use pikutracker_core::app::App;
use pikutracker_core::project::{CHAIN_ENTRIES, Project, TRACKS, Tune};
use pikutracker_core::project_file;
use std::collections::BTreeSet;
use support::status_line;

const PICOTRON_CHECK_PROJECT: &str = include_str!("fixtures/picotron_check_project.ptrk");

fn picotron_check_project() -> Project {
    project_file::parse(PICOTRON_CHECK_PROJECT).unwrap()
}

fn exported(project: Project) -> (App, Vec<u8>) {
    let mut app = App::with_project(project);
    let cart = exported_into_a_new_picotron_cart(&mut app, "check");
    (app, cart)
}

fn effects_played(cart: &[u8], path: &str) -> BTreeSet<char> {
    let image = music_image(cart, path);
    playing_patterns(&image)
        .flat_map(|pattern| playing_tracks(&image, pattern))
        .flatten()
        .flat_map(|track| played_rows(&track).to_vec())
        .filter(|row| plays(row) && row.effect != 0)
        .map(|row| char::from(row.effect))
        .collect()
}

#[test]
fn the_picotron_check_project_has_no_picotron_target_and_three_named_tunes() {
    let project = picotron_check_project();

    assert_eq!(project.picotron_target(), None);
    assert_eq!(project.target_cart(), None);
    let names: Vec<_> = project
        .tunes()
        .iter()
        .map(|tune| project.tune_name(tune.first_row()))
        .collect();
    assert_eq!(
        names,
        [Some("loop_back"), Some("stop"), Some("phrase_loop")]
    );
}

fn loops_a_phrase(project: &Project, tune: Tune) -> bool {
    tune.rows()
        .flat_map(|row| (0..TRACKS).filter_map(move |track| project.song_cell(row, track)))
        .flat_map(|chain| {
            (0..CHAIN_ENTRIES).filter_map(move |index| project.chain(chain).entry(index))
        })
        .any(|entry| project.phrase(entry.phrase()).loops())
}

#[test]
fn the_picotron_check_projects_tunes_end_in_a_loop_back_and_a_stop_and_hold_a_phrase_loop() {
    let project = picotron_check_project();
    let tunes = project.tunes();
    let last_marks: Vec<_> = tunes
        .iter()
        .map(|tune| project.song_row_marks(tune.last_row()))
        .collect();

    assert!(last_marks[0].loop_back);
    assert!(last_marks[1].stop);
    let loops: Vec<_> = tunes
        .iter()
        .map(|&tune| loops_a_phrase(&project, tune))
        .collect();
    assert_eq!(loops, [false, false, true]);
}

#[test]
fn the_picotron_check_project_exports_one_music_file_per_tune_with_no_losses() {
    let (app, cart) = exported(picotron_check_project());

    assert_eq!(
        music_files(&cart),
        [
            "sfx/1_loop_back.sfx",
            "sfx/2_stop.sfx",
            "sfx/3_phrase_loop.sfx"
        ]
    );
    assert_eq!(status_line(&app).trim(), "EXPORTED TO CHECK.P64: 3 FILES.");
}

#[test]
fn the_picotron_check_project_exports_effects_1_to_7_as_picotrons_letters() {
    let (_, cart) = exported(picotron_check_project());

    let played: BTreeSet<char> = music_files(&cart)
        .iter()
        .flat_map(|path| effects_played(&cart, path))
        .collect();

    assert_eq!(played, BTreeSet::from(['s', 'v', '-', '<', '>', 'a', 'b']));
}
