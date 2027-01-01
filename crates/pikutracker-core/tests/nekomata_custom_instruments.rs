mod nekomata_support;
mod picotron_support;
mod support;

use nekomata_support::{Disk, GAME, exported, in_game, log_items, nekomata_export_into, opened};
use picotron_support::{note, project_playing};
use pikutracker_core::app::{Action, App};
use pikutracker_core::project::{
    ChainId, CustomInstrument, InstrumentSound, PhraseId, Project, SfxInstrument, Step,
    WAVEFORM_SAMPLES, WaveformInstrument,
};

use nekomata_support::song::REST;
use std::collections::BTreeMap;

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
    assert_eq!(files, ["song_inst9_bass", "song_insta_sfx"]);
}

fn every_kind_of_instrument() -> Vec<Option<InstrumentSound>> {
    let waveforms = [
        (false, 0, 0),
        (true, 0, 0),
        (false, 1, 0),
        (false, 0, 1),
        (true, 2, 2),
    ]
    .map(|(bass, detune, dampen)| {
        InstrumentSound::Waveform(WaveformInstrument {
            bass,
            detune,
            dampen,
            ..WaveformInstrument::default()
        })
    });
    let sfx = [(0, 0), (1, 0), (0, 1), (1, 2)].map(|(loop_end, dampen)| {
        let mut sound = SfxInstrument {
            steps: vec![note(24, 2, 7)],
            speed: 2,
            loop_end,
            ..SfxInstrument::default()
        };
        sound.filters.set_dampen(dampen);
        InstrumentSound::Sfx(sound)
    });
    std::iter::once(None)
        .chain(waveforms.into_iter().chain(sfx).map(Some))
        .collect()
}

#[test]
fn an_edited_custom_instrument_never_finds_a_kept_file_that_says_something_else() {
    let mut kept: BTreeMap<String, String> = BTreeMap::new();
    for sound in every_kind_of_instrument() {
        for phrase_dampen in 0..=2 {
            let mut project = playing(&[note(30, BASS, 7), note(24, LEAD, 7)]);
            let filters = project.phrase_mut(PhraseId::new(0)).filters_mut();
            filters.set_dampen(phrase_dampen);
            let project = with_custom(project, LEAD, None, square_wave());
            let project = match &sound {
                Some(sound) => with_custom(project, BASS, Some("BASS"), sound.clone()),
                None => project,
            };

            let disk = exported(&project);

            for name in disk.written_in("instruments") {
                let file = disk
                    .written_file(&in_game(&format!("instruments/{name}")))
                    .to_owned();
                assert!(
                    name.starts_with("song_inst9_bass") || name.starts_with("song_insta"),
                    "{name}"
                );
                assert_eq!(
                    kept.entry(name.clone()).or_insert_with(|| file.clone()),
                    &file,
                    "{name}"
                );
            }
        }
    }
}

#[test]
fn a_custom_instrument_the_project_does_not_define_rests_and_writes_no_file() {
    let project = with_custom(
        playing(&[note(30, BASS, 7), note(24, LEAD, 7), note(24, BASS, 7)]),
        LEAD,
        None,
        square_wave(),
    );

    let (mut app, disk) = exported_in_app(&project);

    let steps = disk.song(&in_game(SONG)).played_steps(0, 0);
    let notes: Vec<&str> = steps.iter().map(|step| step.note.as_str()).collect();
    assert_eq!(notes, [REST, "C4", REST]);
    assert_eq!(disk.written_in("instruments"), ["song_insta.lua"]);
    assert_eq!(disk.written_in("sfx"), ["song_insta.wav"]);
    assert_eq!(log_items(&mut app), Vec::<String>::new());
}

#[test]
fn a_silent_phrase_writes_no_instrument_of_its_own_when_something_else_plays() {
    let silent = [note(24, LEAD, 0), note(24, BASS, 0)];
    let mut project = project_playing(
        &[(0, &silent), (1, &[note(24, 2, 5)]), (2, &silent)],
        &[[Some(0), Some(1), None, None]],
    );
    *project.chain_mut(ChainId::new(2)).entry_mut(0) = None;
    project
        .phrase_mut(PhraseId::new(0))
        .filters_mut()
        .set_reverb(1);
    let echoing = InstrumentSound::Waveform(WaveformInstrument {
        reverb: 1,
        ..WaveformInstrument::default()
    });
    let project = with_custom(project, LEAD, None, echoing);

    let (mut app, disk) = exported_in_app(&project);

    assert_eq!(disk.written_in("instruments"), ["song_saw.lua"]);
    assert_eq!(disk.written_in("sfx"), ["song_saw.wav"]);
    assert_eq!(log_items(&mut app), Vec::<String>::new());
}
