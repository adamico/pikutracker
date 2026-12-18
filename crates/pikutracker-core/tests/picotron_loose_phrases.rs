mod picotron_support;
mod support;

use picotron_support::{
    CART_NAME, MUSIC_FILE, exported, exported_into_a_new_picotron_cart, music_files, music_image,
    new_picotron_cart, note, picotron_export, picotron_export_requests, played_rows,
    project_playing, with_target,
};
use pikutracker_core::app::{Action, App, KeyContext, layout};
use pikutracker_core::picotron_cart::{MusicImage, PicotronCart, PicotronRow, Section};
use pikutracker_core::picotron_export::LOOSE_PHRASES_FILE;
use pikutracker_core::project::{
    ChainEntry, ChainId, CustomInstrument, InstrumentSound, PhraseId, Project, Step,
    WaveformInstrument,
};
use pikutracker_core::project_file;
use support::{pane_text, status_line};

fn with_loose_phrase(mut project: Project, id: u8, steps: &[Step]) -> Project {
    let phrase = project.phrase_mut(PhraseId::new(id));
    for (index, step) in steps.iter().enumerate() {
        *phrase.step_mut(index) = *step;
    }
    project
}

fn pitches(rows: &[PicotronRow]) -> Vec<u8> {
    rows.iter().map(|row| row.pitch).collect()
}

#[test]
fn a_loose_phrase_becomes_the_track_numbered_as_the_phrase() {
    let project = with_loose_phrase(Project::new(), 0x1A, &[note(12, 0, 5), note(14, 1, 7)]);

    let cart = exported(project);

    assert_eq!(music_files(&cart), [LOOSE_PHRASES_FILE]);
    let image = music_image(&cart, LOOSE_PHRASES_FILE);
    let track = image.track(0x1A);
    assert_eq!(pitches(&played_rows(&track)[..2]), [36, 38]);
    assert_eq!(image.pattern(0).channel_mask, 0);
}

fn tune_playing_phrase_0() -> Project {
    project_playing(&[(0, &[note(12, 0, 5)])], &[[Some(0), None, None, None]])
}

fn status(app: &App) -> String {
    status_line(app).trim_end().to_owned()
}

fn log_items(app: &App) -> Vec<String> {
    let mut items: Vec<String> = Vec::new();
    for row in 1..layout::RIGHT_SLOT.rows {
        let line = pane_text(app, layout::RIGHT_SLOT, row);
        let line = line.trim();
        if let Some(text) = line
            .strip_prefix("ERR ")
            .or_else(|| line.strip_prefix("WRN "))
        {
            items.push(text.trim().to_owned());
        } else if let Some(item) = items.last_mut().filter(|_| !line.is_empty()) {
            item.push(' ');
            item.push_str(line);
        }
    }
    items
}

fn owned_names(app: &App) -> Vec<String> {
    app.project()
        .picotron_target()
        .unwrap()
        .owned_files
        .iter()
        .map(|file| file.path.clone())
        .collect()
}

fn with(cart: &[u8], path: &str, file: &[u8]) -> Vec<u8> {
    let mut cart = PicotronCart::read(cart).unwrap();
    cart.set_section(Section::binary(path, file));
    cart.write()
}

fn section_file(cart: &[u8], path: &str) -> Option<Vec<u8>> {
    PicotronCart::read(cart)
        .unwrap()
        .section(path)
        .map(|section| section.file().unwrap())
}

fn opened_phrase_after_confirming_the_first_log_item(app: &mut App) -> String {
    app.apply(Action::FocusNext);
    app.apply(Action::Confirm);
    assert_eq!(app.key_context(), KeyContext::PhrasePitch);
    pane_text(app, layout::PHRASE, 0)
}

fn named_waveform(name: &str) -> Option<CustomInstrument> {
    Some(CustomInstrument {
        name: Some(name.to_owned()),
        sound: InstrumentSound::Waveform(WaveformInstrument::default()),
    })
}

#[test]
fn phrases_in_chains_and_empty_phrases_leave_their_tracks_empty() {
    let project = with_loose_phrase(tune_playing_phrase_0(), 2, &[note(20, 0, 5)]);
    let project = with_loose_phrase(project, 5, &[note(22, 0, 5)]);

    let image = music_image(&exported(project), LOOSE_PHRASES_FILE);

    let blank = MusicImage::blank();
    for number in [0, 1, 3, 4, 6] {
        assert_eq!(image.track(number), blank.track(number), "track {number}");
    }
    assert_eq!(played_rows(&image.track(2))[0].pitch, 44);
    assert_eq!(played_rows(&image.track(5))[0].pitch, 46);
}

#[test]
fn a_loose_phrases_track_keeps_its_speed_length_and_loop() {
    let mut project = with_loose_phrase(Project::new(), 7, &[note(12, 0, 5); 12]);
    let phrase = project.phrase_mut(PhraseId::new(7));
    phrase.set_speed(9);
    phrase.set_loop(4, 12);
    let mut short = with_loose_phrase(project, 8, &[note(12, 0, 5); 3]);
    short.phrase_mut(PhraseId::new(8)).set_length(3);

    let image = music_image(&exported(short), LOOSE_PHRASES_FILE);

    let looping = image.track(7);
    assert_eq!(
        (looping.speed, looping.loop_start, looping.loop_end),
        (9, 4, 12)
    );
    assert_eq!(played_rows(&looping).len(), 12);
    let ending = image.track(8);
    assert_eq!((ending.loop_start, ending.loop_end), (3, 0));
    assert_eq!(played_rows(&ending).len(), 3);
}

#[test]
fn a_project_with_tunes_and_loose_phrases_writes_both_and_leaves_the_tune_file_as_it_was() {
    let tune_only = exported(tune_playing_phrase_0());
    let project = with_loose_phrase(tune_playing_phrase_0(), 0x10, &[note(20, 0, 5)]);

    let cart = exported(project);

    assert_eq!(music_files(&cart), [LOOSE_PHRASES_FILE, MUSIC_FILE]);
    assert_eq!(
        section_file(&cart, MUSIC_FILE),
        section_file(&tune_only, MUSIC_FILE)
    );
}

#[test]
fn the_loose_phrases_file_carries_the_built_in_instruments_of_every_music_file() {
    let tune_file = music_image(&exported(tune_playing_phrase_0()), MUSIC_FILE);
    let project = with_loose_phrase(Project::new(), 3, &[note(20, 0, 5)]);

    let image = music_image(&exported(project), LOOSE_PHRASES_FILE);

    for slot in 0..8 {
        assert_eq!(
            image.instrument(slot),
            tune_file.instrument(slot),
            "slot {slot}"
        );
    }
}

#[test]
fn a_phrase_only_in_a_chain_the_song_never_plays_is_not_loose() {
    let mut project = with_loose_phrase(Project::new(), 4, &[note(20, 0, 5)]);
    *project.chain_mut(ChainId::new(4)).entry_mut(0) = Some(ChainEntry::new(PhraseId::new(4)));
    let mut app = with_target(project, CART_NAME);

    let requests = picotron_export_requests(&mut app, &new_picotron_cart());

    assert_eq!(requests, []);
    assert!(
        status(&app).contains("EXPORT FAILED: 1 PROBLEM"),
        "{}",
        status(&app)
    );
    assert_eq!(log_items(&app), ["NOTHING TO EXPORT"]);
}

#[test]
fn a_new_picotron_cart_receives_the_loose_phrases_file() {
    let project = with_loose_phrase(Project::new(), 1, &[note(20, 0, 5)]);
    let mut app = App::with_project(project);

    let cart = exported_into_a_new_picotron_cart(&mut app, "sounds");

    assert_eq!(music_files(&cart), [LOOSE_PHRASES_FILE]);
    assert_eq!(owned_names(&app), [LOOSE_PHRASES_FILE]);
}

#[test]
fn a_filter_loss_on_a_loose_phrase_goes_to_its_first_step() {
    let mut project = with_loose_phrase(Project::new(), 0x1A, &[note(20, 0, 5)]);
    project
        .phrase_mut(PhraseId::new(0x1A))
        .filters_mut()
        .set_noiz(true);
    let mut app = with_target(project, CART_NAME);
    picotron_export(&mut app, &new_picotron_cart());
    assert_eq!(log_items(&app), ["PHRASE 1A LOSES NOIZ ENTER GO TO PHRASE"]);

    let title = opened_phrase_after_confirming_the_first_log_item(&mut app);

    assert!(title.starts_with("PHRASE 1A"), "{title}");
}

#[test]
fn a_custom_instrument_used_by_a_tune_and_a_loose_phrase_is_listed_once() {
    let mut project = project_playing(&[(0, &[note(12, 9, 5)])], &[[Some(0), None, None, None]]);
    project = with_loose_phrase(project, 0x10, &[note(20, 9, 5)]);
    project.set_custom_instrument(9, named_waveform("BASS"));
    let mut app = with_target(project, CART_NAME);

    let cart = picotron_export(&mut app, &new_picotron_cart());

    assert_eq!(
        log_items(&app),
        ["INSTRUMENT 9 BASS IS A TRIANGLE PLACEHOLDER ENTER GO TO NOTE"]
    );
    let image = music_image(&cart, LOOSE_PHRASES_FILE);
    assert_eq!(image.instrument(9).name(), "BASS");
    assert_eq!(played_rows(&image.track(0x10))[0].instrument, 9);
}

#[test]
fn a_custom_instrument_only_a_loose_phrase_uses_goes_to_its_note() {
    let project = with_loose_phrase(
        Project::new(),
        0x10,
        &[note(20, 0, 5), note(20, 9, 0), note(22, 9, 5)],
    );
    let mut project = project;
    project.set_custom_instrument(9, named_waveform("BASS"));
    let mut app = with_target(project, CART_NAME);
    picotron_export(&mut app, &new_picotron_cart());

    let title = opened_phrase_after_confirming_the_first_log_item(&mut app);

    assert!(title.starts_with("PHRASE 10"), "{title}");
    let first_audible_note = pane_text(&app, layout::PHRASE, 8);
    assert!(
        first_audible_note.starts_with("02["),
        "{first_audible_note}"
    );
}

fn exported_loose_phrase() -> (App, Vec<u8>) {
    let project = with_loose_phrase(Project::new(), 1, &[note(20, 0, 5)]);
    let mut app = with_target(project, CART_NAME);
    let cart = picotron_export(&mut app, &new_picotron_cart());
    (app, cart)
}

#[test]
fn the_loose_phrases_file_is_owned_and_survives_a_save_and_reload() {
    let (app, _) = exported_loose_phrase();

    let reloaded = project_file::parse(&project_file::write(app.project())).unwrap();

    assert_eq!(
        owned_names(&App::with_project(reloaded)),
        [LOOSE_PHRASES_FILE]
    );
}

#[test]
fn exporting_again_after_a_fix_overwrites_the_owned_loose_phrases_file_without_asking() {
    let (mut app, cart) = exported_loose_phrase();
    let mut project = app.project().clone();
    project
        .phrase_mut(PhraseId::new(1))
        .step_mut(0)
        .set_pitch(30);
    app = App::with_project(project);

    let again = picotron_export(&mut app, &cart);

    let image = music_image(&again, LOOSE_PHRASES_FILE);
    assert_eq!(played_rows(&image.track(1))[0].pitch, 54);
}

#[test]
fn a_loose_phrases_file_edited_in_picotron_asks_before_it_is_overwritten() {
    let (mut app, cart) = exported_loose_phrase();
    let edited = with(&cart, LOOSE_PHRASES_FILE, b"refined in picotron");

    let requests = picotron_export_requests(&mut app, &edited);

    assert_eq!(requests, []);
    assert_eq!(
        status(&app),
        "SFX/0.SFX CHANGED IN MUSIC.P64  ENTER OVERWRITE  ESC CANCEL"
    );
}

#[test]
fn a_loose_phrases_file_the_project_does_not_own_refuses_the_export_and_goes_to_the_first_loose_phrase()
 {
    let project = with_loose_phrase(Project::new(), 0x2C, &[note(20, 0, 5)]);
    let project = with_loose_phrase(project, 0x31, &[note(20, 0, 5)]);
    let mut app = with_target(project, CART_NAME);
    let theirs = with(
        &new_picotron_cart(),
        LOOSE_PHRASES_FILE,
        b"sounds made in picotron",
    );

    let requests = picotron_export_requests(&mut app, &theirs);

    assert_eq!(requests, []);
    assert_eq!(
        log_items(&app),
        ["SFX/0.SFX IS NOT THIS PROJECT'S: REMOVE IT IN PICOTRON ENTER GO TO PHRASE"]
    );
    assert_eq!(app.project().picotron_target().unwrap().owned_files, []);
    let title = opened_phrase_after_confirming_the_first_log_item(&mut app);
    assert!(title.starts_with("PHRASE 2C"), "{title}");
}

#[test]
fn with_no_loose_phrases_left_the_loose_phrases_file_stays_as_it_is_and_owned() {
    let (app, cart) = exported_loose_phrase();
    let refined = with(&cart, LOOSE_PHRASES_FILE, b"refined in picotron");
    let mut project = app.project().clone();
    *project.phrase_mut(PhraseId::new(1)) = Default::default();
    project = project_with_tune_from(project);
    let mut app = App::with_project(project);

    let written = picotron_export(&mut app, &refined);

    assert_eq!(
        section_file(&written, LOOSE_PHRASES_FILE).as_deref(),
        Some(&b"refined in picotron"[..])
    );
    assert_eq!(owned_names(&app), [MUSIC_FILE, LOOSE_PHRASES_FILE]);
    assert_eq!(status(&app), "EXPORTED TO MUSIC.P64: 1 FILE.");
}

fn project_with_tune_from(mut project: Project) -> Project {
    *project.phrase_mut(PhraseId::new(0)).step_mut(0) = note(12, 0, 5);
    *project.chain_mut(ChainId::new(0)).entry_mut(0) = Some(ChainEntry::new(PhraseId::new(0)));
    project.set_song_cell(0, 0, Some(ChainId::new(0)));
    project
}
