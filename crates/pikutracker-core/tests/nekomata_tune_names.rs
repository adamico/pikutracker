mod nekomata_support;
mod picotron_support;
mod support;

use nekomata_support::{Disk, GAME, in_game, log_items, nekomata_export_into, opened};
use picotron_support::{mark, note, project_playing};
use pikutracker_core::app::{Action, App, layout};
use pikutracker_core::project::{Project, SongRowMarks};
use support::{pane_text, status_line};

const TUNES: &str = "songs/song_tunes.lua";

const STOP: SongRowMarks = SongRowMarks {
    loop_start: false,
    loop_back: false,
    stop: true,
};

fn tunes_named(names: &[Option<&str>]) -> Project {
    let rows: Vec<[Option<u8>; 4]> = names.iter().map(|_| [Some(0), None, None, None]).collect();
    let mut project = project_playing(&[(0, &[note(12, 0, 5)])], &rows);
    for (row, name) in names.iter().enumerate() {
        mark(&mut project, row, STOP);
        project.set_tune_name(row, name.map(str::to_owned));
    }
    project
}

fn exported_in_app(project: &Project) -> (App, Disk) {
    let mut disk = Disk::nekomata_project();
    let mut app = opened(project, "song.ptrk", &mut disk);
    nekomata_export_into(&mut app, &mut disk, GAME);
    (app, disk)
}

fn tune_list(disk: &Disk) -> Vec<(String, usize)> {
    disk.tune_list(&in_game(TUNES)).into_iter().collect()
}

fn listed(pairs: &[(&str, usize)]) -> Vec<(String, usize)> {
    pairs
        .iter()
        .map(|&(name, row)| (name.to_owned(), row))
        .collect()
}

#[test]
fn a_later_tune_with_a_taken_name_is_listed_with_a_suffix() {
    let (_, disk) = exported_in_app(&tunes_named(&[Some("boss"), Some("boss"), Some("boss")]));

    assert_eq!(
        tune_list(&disk),
        listed(&[("boss", 0), ("boss_2", 1), ("boss_3", 2)])
    );
}

#[test]
fn a_name_equal_to_another_tunes_default_name_takes_a_suffix_after_it() {
    let (_, disk) = exported_in_app(&tunes_named(&[None, Some("tune01")]));

    assert_eq!(tune_list(&disk), listed(&[("tune01", 0), ("tune01_2", 1)]));
}

#[test]
fn a_suffix_skips_a_key_another_tune_is_named() {
    let (_, disk) = exported_in_app(&tunes_named(&[Some("boss"), Some("boss"), Some("boss_2")]));

    assert_eq!(
        tune_list(&disk),
        listed(&[("boss", 0), ("boss_2", 2), ("boss_3", 1)])
    );
}

#[test]
fn each_suffixed_tune_is_one_loss_and_the_export_still_writes_everything() {
    let (mut app, disk) = exported_in_app(&tunes_named(&[Some("boss"), None, Some("boss")]));

    disk.song(&in_game("songs/song.lua"));
    assert!(
        status_line(&app).starts_with("! EXPORTED TO GAME: 1 LOSS."),
        "{}",
        status_line(&app)
    );
    assert_eq!(
        log_items(&mut app),
        ["TUNE 3 IS LISTED AS BOSS_2, BOSS IS TAKEN ENTER GO TO SONG"]
    );
}

#[test]
fn selecting_a_tune_name_loss_jumps_to_the_tunes_first_song_row() {
    let (mut app, _) = exported_in_app(&tunes_named(&[Some("boss"), None, Some("boss")]));
    log_items(&mut app);
    app.apply(Action::FocusNext);

    app.apply(Action::Confirm);

    assert_eq!(pane_text(&app, layout::SONG, 4), "02|[00]-- -- -- BOS");
    assert!(!pane_text(&app, layout::SONG, 2).contains('['));
}

#[test]
fn unique_tune_names_give_no_loss() {
    let (app, _) = exported_in_app(&tunes_named(&[Some("boss"), None, Some("tune03")]));

    assert!(
        status_line(&app).starts_with("EXPORTED TO GAME: 0 LOSSES."),
        "{}",
        status_line(&app)
    );
}
