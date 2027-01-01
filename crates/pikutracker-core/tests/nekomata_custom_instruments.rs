mod nekomata_support;
mod picotron_support;
mod support;

use nekomata_support::{Disk, GAME, exported, in_game, log_items, nekomata_export_into, opened};
use picotron_support::{note, project_playing};
use pikutracker_core::app::{Action, App};
use pikutracker_core::project::{
    CustomInstrument, InstrumentSound, PhraseId, Project, SfxInstrument, Step, WAVEFORM_SAMPLES,
    WaveformInstrument,
};

const SONG: &str = "songs/song.lua";
const BASS: u8 = 9;
const LEAD: u8 = 0xA;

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

fn exported_in_app(project: &Project) -> (App, Disk) {
    let mut disk = Disk::nekomata_project();
    let mut app = opened(project, "song.ptrk", &mut disk);
    nekomata_export_into(&mut app, &mut disk, GAME);
    (app, disk)
}

fn two_custom_instruments() -> Project {
    let project = playing(&[note(30, LEAD, 7), note(18, BASS, 7)]);
    with_custom(
        with_custom(project, BASS, Some("BASS"), square_wave()),
        LEAD,
        None,
        InstrumentSound::Sfx(SfxInstrument::default()),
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
fn an_unnamed_custom_instrument_gets_a_file_named_after_its_number() {
    let disk = exported(&two_custom_instruments());

    let song = disk.song(&in_game(SONG));
    let mut files: Vec<&String> = song.instruments.values().collect();
    files.sort();
    assert_eq!(files, ["song_inst9_bass", "song_insta"]);
}
