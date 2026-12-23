mod nekomata_support;
mod picotron_support;
mod support;

use lewton::inside_ogg::OggStreamReader;
use nekomata_support::{
    Disk, USE_THIS_FOLDER, in_folder, log_items, move_to, opened, right_slot_lines,
};
use picotron_support::{mark, note, project_playing};
use pikutracker_core::app::{Action, App, Direction, FileResponse, Launch, SettingsContents};
use pikutracker_core::player::{AudioRequest, PlayId, PlayTarget, Player};
use pikutracker_core::project::{
    ChainId, Claim, PhraseId, Project, SONG_ROWS, SongRowMarks, Step, TRACKS, TargetCart,
};
use pikutracker_core::project_file;
use pikutracker_core::synth::{SAMPLE_RATE, SAMPLES_PER_TICK};
use std::io::Cursor;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use support::{HEADER, one_phrase_in_the_song, play_along, render_song, status_line};

const STEPS_PER_PHRASE: usize = 16;
const LARGEST_ERROR_SHARE: f32 = 0.01;
const STOP: SongRowMarks = SongRowMarks {
    loop_start: false,
    loop_back: false,
    stop: true,
};

struct Decoded {
    rate: u32,
    channels: u8,
    comments: Vec<(String, String)>,
    samples: Vec<f32>,
}

fn decoded(ogg: &[u8]) -> Decoded {
    let mut reader = OggStreamReader::new(Cursor::new(ogg)).unwrap();
    let mut samples = Vec::new();
    while let Some(packet) = reader.read_dec_packet_generic::<Vec<Vec<f32>>>().unwrap() {
        samples.extend(&packet[0]);
    }
    let last_sample = reader.get_last_absgp().unwrap();
    samples.truncate(usize::try_from(last_sample).unwrap());
    Decoded {
        rate: reader.ident_hdr.audio_sample_rate,
        channels: reader.ident_hdr.audio_channels,
        comments: reader.comment_hdr.comment_list,
        samples,
    }
}

fn energy(samples: impl Iterator<Item = f32>) -> f32 {
    samples.map(|sample| sample * sample).sum()
}

fn assert_sounds_like(heard: &[f32], expected: &[f32]) {
    assert_eq!(heard.len(), expected.len());
    let whole = energy(expected.iter().copied());
    assert!(whole > 1.0, "the expected render is silent");
    let error = energy(
        heard
            .iter()
            .zip(expected)
            .map(|(heard, expected)| heard - expected),
    );
    let share = error / whole;
    assert!(share < LARGEST_ERROR_SHARE, "error share {share}");
}

fn two_rows_on_four_tracks() -> Project {
    project_playing(
        &[
            (0, &[note(24, 0, 5), note(28, 0, 5), note(31, 0, 5)]),
            (1, &[note(12, 3, 4); 8]),
            (2, &[note(36, 5, 3); 12]),
            (3, &[note(40, 2, 3); 6]),
            (4, &[note(19, 1, 6); 16]),
        ],
        &[
            [Some(0), Some(1), Some(2), Some(3)],
            [Some(4), None, None, None],
        ],
    )
}

fn phrase_samples(project: &Project, phrase: u8) -> usize {
    let speed = project.phrase(PhraseId::new(phrase)).speed();
    usize::from(speed) * STEPS_PER_PHRASE * SAMPLES_PER_TICK as usize
}

fn song_samples(project: &Project) -> usize {
    phrase_samples(project, 0) + phrase_samples(project, 4)
}

fn only_its_first_row_moved_to(project: &Project, row: usize) -> Project {
    let mut moved = project.clone();
    for track in 0..TRACKS {
        moved.set_song_cell(0, track, None);
        moved.set_song_cell(1, track, None);
        moved.set_song_cell(row, track, project.song_cell(0, track));
    }
    moved.set_song_row_marks(0, SongRowMarks::default());
    moved
}

fn audio_export(app: &mut App, disk: &mut Disk) {
    app.apply(Action::AudioExport);
    disk.serve(app);
    move_to(app, USE_THIS_FOLDER);
    app.apply(Action::Confirm);
    disk.serve(app);
}

fn after_pico8_export_into_a_whole_cart(mut project: Project) -> App {
    project.set_target_cart(Some(TargetCart {
        path: "game.p8".to_owned(),
        claim: Claim {
            sfx: (0..64).collect(),
            first_and_last_pattern: Some((0, 63)),
        },
        claimed_bytes_hash: None,
    }));
    let mut app = App::with_project(project);
    app.apply(Action::Pico8Export);
    app.take_file_requests();
    app.receive_file(FileResponse::BytesRead {
        path: in_folder("game.p8"),
        contents: HEADER.as_bytes().to_vec(),
    });
    assert_eq!(app.take_file_requests(), []);
    app
}

fn with_heard_and_unheard_pitches_out_of_range() -> Project {
    let arpeggio = Step::new(24, 0, 5, 6).unwrap();
    let silent = note(63, 0, 0);
    let mut project = project_playing(
        &[
            (0, &[note(24, 0, 5), note(62, 0, 5), silent]),
            (1, &[arpeggio, silent]),
        ],
        &[[Some(0), None, None, None], [None, None, Some(1), None]],
    );
    for chain in [0, 1] {
        project
            .chain_mut(ChainId::new(chain))
            .entry_mut(0)
            .as_mut()
            .unwrap()
            .set_transpose(2);
    }
    project
}

fn two_tunes_of_65_different_phrases() -> Project {
    let steps: Vec<[Step; 1]> = (0..65)
        .map(|row| [note(row % 48, 0, 1 + row / 48)])
        .collect();
    let phrases: Vec<(u8, &[Step])> = (0..).zip(steps.iter().map(|steps| &steps[..])).collect();
    let song: Vec<[Option<u8>; 4]> = (0..65).map(|row| [Some(row), None, None, None]).collect();
    let mut project = project_playing(&phrases, &song);
    for phrase in 0..65 {
        project.phrase_mut(PhraseId::new(phrase)).set_speed(1);
    }
    mark(&mut project, 31, STOP);
    project
}

#[test]
fn a_tune_is_written_as_an_ogg_file_that_sounds_as_play_song_does() {
    let project = two_rows_on_four_tracks();
    let mut disk = Disk::empty();
    let mut app = opened(&project, "my song.ptrk", &mut disk);

    audio_export(&mut app, &mut disk);

    let file = in_folder("my song_1.ogg");
    assert_eq!(disk.written(), [file.as_path()]);
    let audio = decoded(disk.written_bytes(&file));
    assert_eq!((audio.rate, audio.channels), (SAMPLE_RATE, 1));
    assert_eq!(audio.comments, []);
    let samples = song_samples(&project);
    assert_sounds_like(&audio.samples, &render_song(project, samples));
    assert_eq!(status_line(&app), "EXPORTED 1 AUDIO FILE TO .");
}

#[test]
fn a_tune_ends_at_its_stop_and_starts_at_its_first_song_row() {
    let mut project = two_rows_on_four_tracks();
    mark(&mut project, 0, STOP);
    let one_row = phrase_samples(&project, 0);
    let late = only_its_first_row_moved_to(&project, 3);

    for exported in [&project, &late] {
        let mut disk = Disk::empty();
        let mut app = opened(exported, "song.ptrk", &mut disk);

        audio_export(&mut app, &mut disk);

        let audio = decoded(disk.written_bytes(&in_folder("song_1.ogg")));
        assert_sounds_like(&audio.samples, &render_song(project.clone(), one_row));
    }
}

fn five_tunes() -> Project {
    let mut project = project_playing(
        &[
            (0, &[note(24, 0, 5); 16]),
            (1, &[note(28, 3, 5); 16]),
            (2, &[note(31, 2, 5); 16]),
            (3, &[note(36, 0, 5); 16]),
            (4, &[note(40, 3, 5); 16]),
        ],
        &[
            [Some(0), None, None, None],
            [Some(1), None, None, None],
            [None; TRACKS],
            [None; TRACKS],
            [Some(2), None, None, None],
            [Some(3), Some(0), None, None],
            [Some(4), None, None, None],
            [None; TRACKS],
            [Some(1), None, None, None],
        ],
    );
    mark(&mut project, 0, STOP);
    mark(&mut project, 5, STOP);
    project.set_tune_name(0, Some("title".to_owned()));
    project.set_tune_name(4, Some("boss-2".to_owned()));
    project
}

fn only_rows(project: &Project, rows: RangeInclusive<usize>) -> Project {
    let mut alone = project.clone();
    for row in 0..SONG_ROWS {
        alone.set_song_row_marks(row, SongRowMarks::default());
        for track in 0..TRACKS {
            alone.set_song_cell(row, track, None);
        }
    }
    for (to, from) in rows.enumerate() {
        for track in 0..TRACKS {
            alone.set_song_cell(to, track, project.song_cell(from, track));
        }
    }
    alone
}

#[test]
fn every_tune_is_written_to_its_own_named_file_in_song_order() {
    let project = five_tunes();
    let mut disk = Disk::empty();
    let mut app = opened(&project, "song.ptrk", &mut disk);

    audio_export(&mut app, &mut disk);

    let files = [
        ("song_1_title.ogg", 0..=0),
        ("song_2.ogg", 1..=1),
        ("song_3_boss-2.ogg", 4..=5),
        ("song_4.ogg", 6..=6),
        ("song_5.ogg", 8..=8),
    ];
    assert_eq!(
        disk.written(),
        files.clone().map(|(name, _)| in_folder(name))
    );
    for (name, rows) in files {
        let samples = rows.clone().count() * phrase_samples(&project, 0);
        let audio = decoded(disk.written_bytes(&in_folder(name)));
        assert_sounds_like(
            &audio.samples,
            &render_song(only_rows(&project, rows), samples),
        );
    }
    assert_eq!(status_line(&app), "EXPORTED 5 AUDIO FILES TO .");
}

#[test]
fn files_that_already_exist_are_overwritten_without_a_question() {
    let first = in_folder("song_1_title.ogg");
    let last = in_folder("song_5.ogg");
    let mut disk = Disk::empty().with(&first, "").with(&last, "");
    let mut app = opened(&five_tunes(), "song.ptrk", &mut disk);

    audio_export(&mut app, &mut disk);
    let once = disk.written().to_vec();
    audio_export(&mut app, &mut disk);

    assert_eq!(once.len(), 5);
    assert!(once.contains(&first) && once.contains(&last));
    assert_eq!(disk.written()[once.len()..], once);
    assert_eq!(status_line(&app), "EXPORTED 5 AUDIO FILES TO .");
}

#[test]
fn the_file_list_offers_folders_only_and_opens_on_the_projects_folder_every_time() {
    let mut disk = Disk::empty()
        .with(&in_folder("game/music/old.ogg"), "")
        .with(&in_folder("other.ptrk"), "")
        .with(&in_folder("cart.p8"), "");
    let mut app = opened(&two_rows_on_four_tracks(), "song.ptrk", &mut disk);
    app.apply(Action::AudioExport);
    disk.serve(&mut app);
    let on_the_projects_folder = right_slot_lines(&app);
    assert_eq!(
        on_the_projects_folder[..5],
        ["AUDIO EXPORT", ".", ">USE THIS FOLDER", " ../", " game/"]
    );
    assert!(on_the_projects_folder[5..].iter().all(String::is_empty));

    move_to(&mut app, "game/");
    app.apply(Action::Confirm);
    disk.serve(&mut app);
    move_to(&mut app, USE_THIS_FOLDER);
    app.apply(Action::Confirm);
    disk.serve(&mut app);

    assert_eq!(disk.written(), [in_folder("game/song_1.ogg")]);
    assert_eq!(status_line(&app), "EXPORTED 1 AUDIO FILE TO GAME");
    app.apply(Action::AudioExport);
    disk.serve(&mut app);
    assert_eq!(right_slot_lines(&app), on_the_projects_folder);
}

#[test]
fn escape_cancels_the_file_list_without_writing() {
    let mut disk = Disk::empty();
    let mut app = opened(&two_rows_on_four_tracks(), "song.ptrk", &mut disk);
    let panes = right_slot_lines(&app);

    app.apply(Action::AudioExport);
    disk.serve(&mut app);
    app.apply(Action::Cancel);
    disk.serve(&mut app);

    assert_eq!(right_slot_lines(&app), panes);
    assert_eq!(disk.written(), [] as [&Path; 0]);
}

#[test]
fn an_unsaved_project_is_exported_under_the_name_untitled() {
    let mut disk = Disk::empty();
    let mut app = App::with_project(two_rows_on_four_tracks());

    audio_export(&mut app, &mut disk);

    assert_eq!(disk.written(), [in_folder("Untitled_1.ogg")]);
}

#[test]
fn muted_and_soloed_tracks_are_still_in_the_file() {
    let project = two_rows_on_four_tracks();
    let samples = song_samples(&project);
    let expected = render_song(project.clone(), samples);
    for silencing in [
        Action::Mute { track_number: 1 },
        Action::Solo { track_number: 3 },
    ] {
        let mut disk = Disk::empty();
        let mut app = opened(&project, "song.ptrk", &mut disk);
        app.apply(silencing);

        audio_export(&mut app, &mut disk);

        let audio = decoded(disk.written_bytes(&in_folder("song_1.ogg")));
        assert_sounds_like(&audio.samples, &expected);
    }
}

#[test]
fn a_play_that_is_running_carries_on_through_the_export() {
    let project = two_rows_on_four_tracks();
    let before = 5_000;
    let after = 20_000;
    let mut disk = Disk::empty();
    let mut app = opened(&project, "song.ptrk", &mut disk);
    let mut player = Player::new();
    app.apply(Action::PlaySongFromCursor);
    let mut heard = play_along(&mut app, &mut player, before);

    audio_export(&mut app, &mut disk);
    assert_eq!(app.take_audio_requests(), []);
    heard.extend(play_along(&mut app, &mut player, after));

    assert_eq!(disk.written().len(), 1);
    support::assert_same_samples(&heard, &render_song(project, before + after));
}

#[test]
fn audio_export_is_not_an_edit() {
    let project = two_rows_on_four_tracks();
    let mut disk = Disk::empty();
    let mut app = opened(&project, "song.ptrk", &mut disk);

    audio_export(&mut app, &mut disk);

    assert_eq!(*app.project(), project);
    assert!(!app.has_unsaved_changes());
    app.apply(Action::Undo);
    assert_eq!(status_line(&app), "NOTHING TO UNDO");
}

#[test]
fn the_folder_is_saved_in_neither_the_project_nor_the_state_file() {
    let state_file = PathBuf::from("/state/state.ron");
    let song = in_folder("song.ptrk");
    let mut disk = Disk::empty()
        .with(&song, &project_file::write(&two_rows_on_four_tracks()))
        .with(&in_folder("game/readme.txt"), "");
    let mut app = App::new();
    app.launch(Launch {
        config_file: None,
        config: SettingsContents::Missing,
        state_file: Some(state_file.clone()),
        state: SettingsContents::Missing,
        directory: PathBuf::from("."),
    });
    app.apply(Action::OpenProject);
    disk.serve(&mut app);
    move_to(&mut app, "song.ptrk");
    app.apply(Action::Confirm);
    disk.serve(&mut app);
    app.apply(Action::AudioExport);
    disk.serve(&mut app);
    move_to(&mut app, "game/");
    app.apply(Action::Confirm);
    disk.serve(&mut app);
    move_to(&mut app, USE_THIS_FOLDER);
    app.apply(Action::Confirm);
    disk.serve(&mut app);
    app.apply(Action::Save);
    disk.serve(&mut app);

    assert!(disk.written().contains(&in_folder("game/song_1.ogg")));
    for saved in [&state_file, &song] {
        assert!(!disk.written_file(saved).contains("game"), "{saved:?}");
    }
}

#[test]
fn a_file_that_cannot_be_written_is_reported() {
    let mut disk = Disk::empty().failing_to_write(&in_folder("song_1.ogg"), "disk full");
    let mut app = opened(&one_phrase_in_the_song(), "song.ptrk", &mut disk);

    audio_export(&mut app, &mut disk);

    assert_eq!(
        status_line(&app),
        "! CANNOT EXPORT TO SONG_1.OGG: DISK FULL"
    );
}

#[test]
fn no_tunes_and_no_loose_phrases_writes_nothing_and_says_so() {
    let mut disk = Disk::empty();
    let mut app = opened(&Project::new(), "song.ptrk", &mut disk);

    audio_export(&mut app, &mut disk);

    assert_eq!(disk.written(), [] as [&Path; 0]);
    assert_eq!(status_line(&app), "NOTHING TO EXPORT");
}

#[test]
fn heard_pitches_out_of_range_are_refused_as_pico8_export_refuses_them() {
    let project = with_heard_and_unheard_pitches_out_of_range();
    let expected = [
        "PHRASE 00 STEP 01 ON T1 IS OUTSIDE C-0 TO D#5 ENTER GO TO NOTE",
        "PHRASE 01 STEP 01 ON T3 IS OUTSIDE C-0 TO D#5 ENTER GO TO NOTE",
    ];

    for item in 0..expected.len() {
        let mut disk = Disk::empty();
        let mut app = App::with_project(project.clone());
        audio_export(&mut app, &mut disk);
        let mut pico8 = after_pico8_export_into_a_whole_cart(project.clone());

        assert_eq!(disk.written(), [] as [&Path; 0]);
        assert_eq!(status_line(&app), status_line(&pico8));
        assert!(status_line(&app).contains("EXPORT FAILED: 2 PROBLEMS"));
        for refused in [&mut app, &mut pico8] {
            assert_eq!(log_items(refused), expected);
            refused.apply(Action::FocusNext);
            for _ in 0..item {
                refused.apply(Action::Move(Direction::Down));
            }
            refused.apply(Action::Confirm);
        }
        assert_eq!(app.grid().text_dump(), pico8.grid().text_dump());
        app.apply(Action::Clear);
        let jumped_to = PhraseId::new(item as u8);
        assert_ne!(
            app.project().phrase(jumped_to).step(1),
            project.phrase(jumped_to).step(1)
        );
    }
}

#[test]
fn a_song_too_big_for_a_cart_exports_every_tune() {
    let project = two_tunes_of_65_different_phrases();
    let mut pico8 = after_pico8_export_into_a_whole_cart(project.clone());
    assert_eq!(
        log_items(&mut pico8),
        [
            "NEEDS 65 SFX, THE CLAIM HAS 64 ^T EDIT CLAIM",
            "NEEDS 65 PATTERNS, THE CLAIM HAS 64 ^T EDIT CLAIM",
        ]
    );
    let mut disk = Disk::empty();
    let mut app = opened(&project, "song.ptrk", &mut disk);

    audio_export(&mut app, &mut disk);

    let files = [("song_1.ogg", 0..=31), ("song_2.ogg", 32..=64)];
    assert_eq!(
        disk.written(),
        files.clone().map(|(name, _)| in_folder(name))
    );
    assert_eq!(status_line(&app), "EXPORTED 2 AUDIO FILES TO .");
    for (name, rows) in files {
        let samples = rows.clone().count() * phrase_samples(&project, 0);
        assert_sounds_like(
            &decoded(disk.written_bytes(&in_folder(name))).samples,
            &render_song(only_rows(&project, rows), samples),
        );
    }
}

fn three_rows_of_different_ticks() -> Project {
    let mut project = project_playing(
        &[
            (0, &[note(24, 0, 5); 16]),
            (1, &[note(31, 3, 5); 16]),
            (2, &[note(36, 2, 5); 16]),
        ],
        &[
            [Some(0), None, None, None],
            [Some(1), None, None, None],
            [Some(2), None, None, None],
        ],
    );
    for (phrase, speed) in [(0, 4), (1, 6), (2, 10)] {
        project.phrase_mut(PhraseId::new(phrase)).set_speed(speed);
    }
    project
}

const FIRST_ROW_SAMPLES: usize = 4 * 16 * 183;
const SECOND_ROW_SAMPLES: usize = 6 * 16 * 183;
const THIRD_ROW_SAMPLES: usize = 10 * 16 * 183;
const ALL_ROWS_SAMPLES: usize = FIRST_ROW_SAMPLES + SECOND_ROW_SAMPLES + THIRD_ROW_SAMPLES;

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

fn marked(mut project: Project, marks: &[(usize, SongRowMarks)]) -> Project {
    for &(row, marks) in marks {
        mark(&mut project, row, marks);
    }
    project
}

fn exported_only_tune(project: &Project) -> Decoded {
    let mut disk = Disk::empty();
    let mut app = opened(project, "song.ptrk", &mut disk);
    audio_export(&mut app, &mut disk);
    let file = in_folder("song_1.ogg");
    assert_eq!(disk.written(), [file.as_path()]);
    decoded(disk.written_bytes(&file))
}

fn loop_comments(start: usize, length: usize) -> Vec<(String, String)> {
    vec![
        ("LOOPSTART".to_owned(), start.to_string()),
        ("LOOPLENGTH".to_owned(), length.to_string()),
    ]
}

#[test]
fn a_looping_tune_holds_its_intro_and_its_looped_part_once_and_marks_the_loop() {
    let rows = three_rows_of_different_ticks();
    let project = marked(rows.clone(), &[(1, LOOP_START), (2, LOOP_BACK)]);

    let audio = exported_only_tune(&project);

    assert_sounds_like(&audio.samples, &render_song(rows, ALL_ROWS_SAMPLES));
    assert_eq!(
        audio.comments,
        loop_comments(FIRST_ROW_SAMPLES, SECOND_ROW_SAMPLES + THIRD_ROW_SAMPLES)
    );
}

#[test]
fn a_loop_back_with_no_loop_start_loops_from_song_row_00() {
    let rows = three_rows_of_different_ticks();
    let project = marked(rows.clone(), &[(2, LOOP_BACK)]);

    let audio = exported_only_tune(&project);

    assert_sounds_like(&audio.samples, &render_song(rows, ALL_ROWS_SAMPLES));
    assert_eq!(audio.comments, loop_comments(0, ALL_ROWS_SAMPLES));
}

#[test]
fn a_tune_that_does_not_jump_back_has_no_loop_comments() {
    let rows = three_rows_of_different_ticks();
    let loop_back_and_stop = SongRowMarks {
        stop: true,
        ..LOOP_BACK
    };
    for ending in [STOP, loop_back_and_stop, SongRowMarks::default()] {
        let project = marked(rows.clone(), &[(1, LOOP_START), (2, ending)]);

        let audio = exported_only_tune(&project);

        assert_sounds_like(&audio.samples, &render_song(rows.clone(), ALL_ROWS_SAMPLES));
        assert_eq!(audio.comments, []);
    }
}

#[test]
fn a_loop_back_before_its_own_tune_makes_the_whole_song_one_looping_file() {
    let rows = three_rows_of_different_ticks();
    for earlier_ending in [STOP, LOOP_BACK] {
        let mut project = rows.clone();
        for row in [1, 2] {
            project.set_song_cell(row + 1, 0, rows.song_cell(row, 0));
        }
        project.set_song_cell(1, 0, None);
        let project = marked(
            project,
            &[
                (0, earlier_ending),
                (
                    2,
                    SongRowMarks {
                        loop_start: true,
                        ..earlier_ending
                    },
                ),
                (3, LOOP_BACK),
            ],
        );

        let audio = exported_only_tune(&project);

        assert_sounds_like(&audio.samples, &render_song(rows.clone(), ALL_ROWS_SAMPLES));
        assert_eq!(
            audio.comments,
            loop_comments(FIRST_ROW_SAMPLES, SECOND_ROW_SAMPLES + THIRD_ROW_SAMPLES)
        );
    }
}

#[test]
fn a_reverb_tail_past_the_last_tick_is_cut_off() {
    let mut rows = three_rows_of_different_ticks();
    rows.phrase_mut(PhraseId::new(2))
        .filters_mut()
        .set_reverb(2);
    let past_the_end = render_song(marked(rows.clone(), &[(2, STOP)]), ALL_ROWS_SAMPLES + 183);
    assert!(energy(past_the_end[ALL_ROWS_SAMPLES..].iter().copied()) > 0.1);

    for ending in [STOP, LOOP_BACK] {
        let audio = exported_only_tune(&marked(rows.clone(), &[(2, ending)]));

        assert_sounds_like(&audio.samples, &past_the_end[..ALL_ROWS_SAMPLES]);
    }
}

fn with_loose_phrase(mut project: Project, id: u8, speed: i32, steps: &[Step]) -> Project {
    let phrase = project.phrase_mut(PhraseId::new(id));
    phrase.set_speed(speed);
    for (index, step) in steps.iter().enumerate() {
        *phrase.step_mut(index) = *step;
    }
    project
}

fn render_phrase(project: &Project, id: u8, samples: usize) -> Vec<f32> {
    let mut player = Player::new();
    player.handle(AudioRequest::Play {
        play: PlayId::FIRST,
        project: Arc::new(project.clone()),
        target: PlayTarget::Phrase {
            phrase: PhraseId::new(id),
            transpose: 0,
            from_step: 0,
        },
    });
    player.render(samples)
}

#[test]
fn loose_phrases_are_written_after_the_tunes_in_phrase_order() {
    let project = two_rows_on_four_tracks();
    let project = with_loose_phrase(project, 0x1A, 6, &[note(20, 0, 5); 16]);
    let project = with_loose_phrase(project, 0x05, 3, &[note(33, 3, 5); 16]);
    let mut disk = Disk::empty();
    let mut app = opened(&project, "my song.ptrk", &mut disk);

    audio_export(&mut app, &mut disk);

    let names = ["my song_1.ogg", "my song_sfx_05.ogg", "my song_sfx_1A.ogg"];
    assert_eq!(disk.written(), names.map(in_folder));
    assert_eq!(status_line(&app), "EXPORTED 3 AUDIO FILES TO .");
    for (name, id, samples) in [
        (names[1], 0x05, 3 * 16 * 183),
        (names[2], 0x1A, 6 * 16 * 183),
    ] {
        let audio = decoded(disk.written_bytes(&in_folder(name)));
        assert_eq!((audio.rate, audio.channels), (SAMPLE_RATE, 1));
        assert_eq!(audio.comments, []);
        assert_sounds_like(&audio.samples, &render_phrase(&project, id, samples));
    }
}

fn exported_only_loose_phrase(project: &Project, name: &str) -> Decoded {
    let mut disk = Disk::empty();
    let mut app = opened(project, "bank.ptrk", &mut disk);
    audio_export(&mut app, &mut disk);
    let file = in_folder(name);
    assert_eq!(disk.written(), [file.as_path()]);
    assert_eq!(status_line(&app), "EXPORTED 1 AUDIO FILE TO .");
    decoded(disk.written_bytes(&file))
}

const LOOSE_SPEED: usize = 5;
const LOOSE_STEP_SAMPLES: usize = LOOSE_SPEED * 183;

fn full_loose_phrase(loop_start: i32, loop_end: i32) -> Project {
    let steps: Vec<Step> = (0..32).map(|step| note(12 + step, 0, 5)).collect();
    let mut project = with_loose_phrase(Project::new(), 7, LOOSE_SPEED as i32, &steps);
    project
        .phrase_mut(PhraseId::new(7))
        .set_loop(loop_start, loop_end);
    project
}

fn assert_silent_past_step_32(samples: &[f32]) {
    const FADE_SAMPLES: usize = 1024;
    let past = &samples[32 * LOOSE_STEP_SAMPLES + FADE_SAMPLES..];
    assert!(!past.is_empty());
    assert!(past.iter().all(|sample| sample.abs() < 0.001));
}

#[test]
fn a_loose_phrase_without_a_phrase_loop_plays_once_up_to_its_length() {
    for ((loop_start, loop_end), steps) in [((3, 0), 3), ((0, 0), 32), ((20, 10), 32)] {
        let project = full_loose_phrase(loop_start, loop_end);

        let audio = exported_only_loose_phrase(&project, "bank_sfx_07.ogg");

        let samples = steps * LOOSE_STEP_SAMPLES;
        assert_sounds_like(&audio.samples, &render_phrase(&project, 7, samples));
        assert_eq!(audio.comments, []);
    }
}

#[test]
fn steps_past_32_are_silent_in_a_loose_phrases_file() {
    let project = full_loose_phrase(48, 0);

    let audio = exported_only_loose_phrase(&project, "bank_sfx_07.ogg");

    let samples = 48 * LOOSE_STEP_SAMPLES;
    assert_sounds_like(&audio.samples, &render_phrase(&project, 7, samples));
    assert_silent_past_step_32(&audio.samples);
    assert_eq!(audio.comments, []);
}

#[test]
fn a_phrase_loop_is_held_once_after_its_lead_in_and_marked() {
    for (loop_start, loop_end) in [(0, 8), (4, 12), (31, 32)] {
        let project = full_loose_phrase(loop_start, loop_end);
        let (start, end) = (loop_start as usize, loop_end as usize);

        let audio = exported_only_loose_phrase(&project, "bank_sfx_07.ogg");

        let samples = end * LOOSE_STEP_SAMPLES;
        assert_sounds_like(&audio.samples, &render_phrase(&project, 7, samples));
        assert_eq!(
            audio.comments,
            loop_comments(
                start * LOOSE_STEP_SAMPLES,
                (end - start) * LOOSE_STEP_SAMPLES
            )
        );
    }
}

#[test]
fn a_phrase_loop_past_step_32_keeps_its_silent_steps_in_the_file() {
    for (loop_start, loop_end) in [(28, 40), (36, 48)] {
        let project = full_loose_phrase(loop_start, loop_end);
        let (start, end) = (loop_start as usize, loop_end as usize);

        let audio = exported_only_loose_phrase(&project, "bank_sfx_07.ogg");

        let samples = end * LOOSE_STEP_SAMPLES;
        assert_sounds_like(&audio.samples, &render_phrase(&project, 7, samples));
        assert_silent_past_step_32(&audio.samples);
        assert_eq!(
            audio.comments,
            loop_comments(
                start * LOOSE_STEP_SAMPLES,
                (end - start) * LOOSE_STEP_SAMPLES
            )
        );
    }
}

#[test]
fn a_loose_phrase_with_no_sounding_step_is_a_silent_file_of_its_length() {
    let project = with_loose_phrase(Project::new(), 7, 9, &[note(24, 0, 0); 4]);

    let audio = exported_only_loose_phrase(&project, "bank_sfx_07.ogg");

    assert_eq!(audio.samples.len(), 9 * 16 * 183);
    assert!(audio.samples.iter().all(|sample| sample.abs() < 0.001));
}

#[test]
fn the_shortest_loose_phrase_is_one_tick_long() {
    let mut project = with_loose_phrase(Project::new(), 7, 1, &[note(48, 3, 7)]);
    project.phrase_mut(PhraseId::new(7)).set_length(1);

    let audio = exported_only_loose_phrase(&project, "bank_sfx_07.ogg");

    assert_eq!(audio.samples.len(), 183);
}

#[test]
fn a_phrase_only_in_a_chain_the_song_never_plays_is_not_a_sound_effect() {
    let project = project_playing(&[(3, &[note(24, 0, 5)])], &[]);
    let project = with_loose_phrase(project, 7, 4, &[note(24, 0, 5); 8]);

    exported_only_loose_phrase(&project, "bank_sfx_07.ogg");
}
