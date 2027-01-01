mod nekomata_support;
mod picotron_support;
mod support;

use nekomata_support::plain_data::{self, Table};
use nekomata_support::{Disk, GAME, exported, in_game, log_items, nekomata_export_into, opened};
use picotron_support::{note, project_playing};
use pikutracker_core::app::{Action, App, Direction};
use pikutracker_core::project::{
    CustomInstrument, Filters, InstrumentSound, PhraseId, Project, SfxInstrument, Step,
    WAVEFORM_SAMPLES, WaveformInstrument,
};
use support::status_line;

const SONG: &str = "songs/song.lua";
const BASS: u8 = 9;
const LEAD: u8 = 0xA;
const UNDEFINED: u8 = 0xB;
const TRIANGLE: u8 = 0;
const SAW: u8 = 2;
const PULSE: u8 = 4;
const ORGAN: u8 = 5;

fn with_custom(
    mut project: Project,
    instrument: u8,
    name: Option<&str>,
    sound: InstrumentSound,
) -> Project {
    project.set_custom_instrument(
        instrument,
        Some(CustomInstrument {
            name: name.map(str::to_owned),
            sound,
        }),
    );
    project
}

fn playing(steps: &[Step]) -> Project {
    let mut project = project_playing(&[(0, steps)], &[[Some(0), None, None, None]]);
    project
        .phrase_mut(PhraseId::new(0))
        .set_length(steps.len() as i32);
    project
}

fn square_wave() -> InstrumentSound {
    InstrumentSound::Waveform(WaveformInstrument {
        samples: std::array::from_fn(|index| {
            if index < WAVEFORM_SAMPLES / 2 {
                60
            } else {
                -60
            }
        }),
        ..WaveformInstrument::default()
    })
}

fn sfx(steps: &[Step]) -> InstrumentSound {
    InstrumentSound::Sfx(SfxInstrument {
        steps: steps.to_vec(),
        speed: 4,
        filters: Filters::default(),
        loop_start: 0,
        loop_end: 0,
    })
}

fn silent() -> Step {
    Step::default()
}

fn instrument_table(disk: &Disk, file: &str) -> Table {
    plain_data::read(disk.written_file(&in_game(file))).unwrap()
}

fn built_in_file(instrument: u8, file: &str) -> Table {
    instrument_table(&exported(&playing(&[note(30, instrument, 7)])), file)
}

fn exported_in_app(project: &Project) -> (App, Disk) {
    let mut disk = Disk::nekomata_project();
    let mut app = opened(project, "song.ptrk", &mut disk);
    nekomata_export_into(&mut app, &mut disk, GAME);
    (app, disk)
}

fn two_sfx_instruments() -> Project {
    let project = playing(&[note(30, LEAD, 7), note(18, BASS, 7)]);
    let project = with_custom(project, BASS, Some("BASS"), sfx(&[note(5, PULSE, 3)]));
    with_custom(
        project,
        LEAD,
        None,
        sfx(&[silent(), note(0, SAW, 5), note(0, ORGAN, 5)]),
    )
}

#[test]
fn a_waveform_instrument_keeps_its_name_and_is_no_loss() {
    let project = with_custom(
        playing(&[note(30, BASS, 7)]),
        BASS,
        Some("Lo-Fi"),
        square_wave(),
    );

    let (mut app, disk) = exported_in_app(&project);

    let song = disk.song(&in_game(SONG));
    assert_eq!(
        song.instruments.values().collect::<Vec<_>>(),
        ["song_inst9_lo_fi"]
    );
    assert_eq!(disk.written_in("instruments"), ["song_inst9_lo_fi.lua"]);
    assert_eq!(log_items(&mut app), Vec::<String>::new());
}

#[test]
fn a_waveform_instruments_reverb_is_a_loss_that_opens_it() {
    for (name, loss) in [
        (Some("BASS"), "INSTRUMENT 9 BASS LOSES REVERB"),
        (None, "INSTRUMENT 9 LOSES REVERB"),
    ] {
        let echoing = InstrumentSound::Waveform(WaveformInstrument {
            reverb: 1,
            ..WaveformInstrument::default()
        });
        let project = with_custom(playing(&[note(30, BASS, 7)]), BASS, name, echoing);

        let (mut app, _) = exported_in_app(&project);

        assert_eq!(
            log_items(&mut app),
            [format!("{loss} ENTER GO TO INSTRUMENT")]
        );
        app.apply(Action::FocusNext);
        app.apply(Action::Confirm);
        let grid = app.grid().text_dump();
        assert!(grid.starts_with("INSTRUMENT 9"), "{grid}");
    }
}

#[test]
fn an_sfx_instrument_gets_a_stand_in_built_like_the_built_in_instrument_of_its_first_note() {
    let project = with_custom(
        playing(&[note(30, BASS, 7)]),
        BASS,
        Some("BASS"),
        sfx(&[silent(), note(5, PULSE, 3), note(0, ORGAN, 7)]),
    );

    let disk = exported(&project);

    assert_eq!(
        instrument_table(&disk, "instruments/song_inst9_bass.lua"),
        built_in_file(PULSE, "instruments/song_pulse.lua")
    );
    assert_eq!(disk.written_in("sfx"), ["song_pulse.wav"]);
}

#[test]
fn an_unnamed_custom_instrument_gets_a_stand_in_named_after_its_number() {
    let disk = exported(&two_sfx_instruments());

    let song = disk.song(&in_game(SONG));
    let mut files: Vec<&String> = song.instruments.values().collect();
    files.sort();
    assert_eq!(files, ["song_inst9_bass", "song_insta"]);
    assert_eq!(
        instrument_table(&disk, "instruments/song_insta.lua"),
        built_in_file(SAW, "instruments/song_saw.lua")
    );
}

#[test]
fn a_custom_instrument_the_project_does_not_define_gets_a_triangle_stand_in() {
    let disk = exported(&playing(&[note(30, UNDEFINED, 7)]));

    disk.song(&in_game(SONG));
    assert_eq!(
        instrument_table(&disk, "instruments/song_instb.lua"),
        built_in_file(TRIANGLE, "instruments/song_triangle.lua")
    );
}

#[test]
fn each_stand_in_is_one_loss_naming_the_custom_instrument_and_its_built_in_instrument() {
    let (mut app, _) = exported_in_app(&two_sfx_instruments());

    assert!(
        status_line(&app).starts_with("! EXPORTED TO GAME: 2 LOSSES."),
        "{}",
        status_line(&app)
    );
    assert_eq!(
        log_items(&mut app),
        [
            "INSTRUMENT 9 BASS IS A PULSE STAND-IN ENTER GO TO INSTRUMENT",
            "INSTRUMENT A IS A SAW STAND-IN ENTER GO TO INSTRUMENT",
        ]
    );
}

#[test]
fn selecting_a_stand_in_loss_opens_its_custom_instrument() {
    let (mut app, _) = exported_in_app(&two_sfx_instruments());
    log_items(&mut app);
    app.apply(Action::FocusNext);
    app.apply(Action::Move(Direction::Down));

    app.apply(Action::Confirm);

    let grid = app.grid().text_dump();
    assert!(grid.starts_with("INSTRUMENT A"), "{grid}");
}

#[test]
fn a_stand_in_designed_in_nekomata_is_kept_and_its_loss_still_listed() {
    let designed = "return { model = synth.FM, volume = 0.8 }\n";
    let mut disk =
        Disk::nekomata_project().with(&in_game("instruments/song_inst9_bass.lua"), designed);
    let project = with_custom(
        playing(&[note(30, BASS, 7)]),
        BASS,
        Some("BASS"),
        sfx(&[note(5, PULSE, 3)]),
    );
    let mut app = opened(&project, "song.ptrk", &mut disk);

    nekomata_export_into(&mut app, &mut disk, GAME);

    assert!(
        !disk
            .written()
            .contains(&in_game("instruments/song_inst9_bass.lua"))
    );
    assert_eq!(
        disk.file(&in_game("instruments/song_inst9_bass.lua")),
        Some(designed)
    );
    assert_eq!(
        log_items(&mut app),
        ["INSTRUMENT 9 BASS IS A PULSE STAND-IN ENTER GO TO INSTRUMENT"]
    );
}
