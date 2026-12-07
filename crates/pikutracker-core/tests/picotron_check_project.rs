mod picotron_support;
mod support;

use picotron_support::{answer_listing, in_folder, music_image, one_write, type_name};
use pikutracker_core::app::{Action, App, FileResponse};
use pikutracker_core::picotron_cart::{PicotronCart, PicotronRow};
use pikutracker_core::project::Project;
use pikutracker_core::project_file;
use std::collections::BTreeSet;
use support::status_line;

const PICOTRON_CHECK_PROJECT: &str = include_str!("fixtures/picotron_check_project.ptrk");

fn picotron_check_project() -> Project {
    project_file::parse(PICOTRON_CHECK_PROJECT).unwrap()
}

fn exported_into_a_new_picotron_cart(project: Project) -> (App, Vec<u8>) {
    let mut app = App::with_project(project);
    app.apply(Action::PicotronExport);
    answer_listing(&mut app, &[]);
    type_name(&mut app, "check");
    app.apply(Action::Confirm);
    let (path, _) = one_write(&mut app);
    app.receive_file(FileResponse::Written { path });
    let (path, cart) = one_write(&mut app);
    assert_eq!(path, in_folder("check.p64"));
    app.receive_file(FileResponse::Written { path });
    (app, cart)
}

fn music_files(cart: &[u8]) -> Vec<String> {
    PicotronCart::read(cart)
        .unwrap()
        .sections()
        .iter()
        .map(|section| section.path().to_owned())
        .filter(|path| path.ends_with(".sfx"))
        .collect()
}

fn effects_played(cart: &[u8], path: &str) -> BTreeSet<char> {
    let image = music_image(cart, path);
    (0..)
        .map(|index| image.pattern(index))
        .take_while(|pattern| pattern.channel_mask != 0)
        .flat_map(|pattern| {
            (0..8)
                .filter(move |channel| pattern.channel_mask & (1 << channel) != 0)
                .map(move |channel| pattern.tracks[channel])
        })
        .flat_map(|track| {
            let track = image.track(usize::from(track));
            track.rows[..usize::from(track.length)].to_vec()
        })
        .filter(|row| row.volume != PicotronRow::EMPTY && row.volume > 0 && row.effect != 0)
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

#[test]
fn the_picotron_check_project_exports_one_music_file_per_tune_with_no_losses() {
    let (app, cart) = exported_into_a_new_picotron_cart(picotron_check_project());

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
fn the_picotron_check_project_plays_effects_1_to_7_in_picotron() {
    let (_, cart) = exported_into_a_new_picotron_cart(picotron_check_project());

    let played: BTreeSet<char> = music_files(&cart)
        .iter()
        .flat_map(|path| effects_played(&cart, path))
        .collect();

    assert_eq!(played, BTreeSet::from(['s', 'v', '-', '<', '>', 'a', 'b']));
}
