use crate::picotron_support::{STOP, mark, project_playing};
use pikutracker_core::project::{
    ChainEntry, ChainId, CustomInstrument, Filters, InstrumentSound, PhraseId, Project,
    SfxInstrument, Step, WaveformInstrument,
};
use pikutracker_core::project_file;
use std::f32::consts::TAU;

const STEADY_WINDOW_TICKS: u32 = 16;
const MOVING_WINDOW_TICKS: u32 = 4;
const PITCHES: [u8; 8] = [12, 19, 24, 31, 36, 43, 48, 55];
const LEAPING: [u8; 8] = [24, 31, 24, 36, 43, 36, 48, 36];
const TRIANGLE: u8 = 0;
const SAW: u8 = 2;
const SQUARE: u8 = 3;
const NOISE: u8 = 6;
const CUSTOM: u8 = 8;
const NONE: u8 = 0;
const SLIDE: u8 = 1;
const VIBRATO: u8 = 2;
const DROP: u8 = 3;
const FADE_IN: u8 = 4;
const FADE_OUT: u8 = 5;
const FAST_ARPEGGIO: u8 = 6;
const SLOW_ARPEGGIO: u8 = 7;
const BUILT_IN_NAMES: [&str; 8] = [
    "triangle",
    "tilted_saw",
    "saw",
    "square",
    "pulse",
    "organ",
    "noise",
    "phaser",
];

pub struct TestProject {
    pub name: &'static str,
    pub project: Project,
    pub window_ticks: u32,
}

impl TestProject {
    fn steady(name: &'static str, project: Project) -> Self {
        Self {
            name,
            project,
            window_ticks: STEADY_WINDOW_TICKS,
        }
    }

    fn moving(name: &'static str, project: Project) -> Self {
        Self {
            name,
            project,
            window_ticks: MOVING_WINDOW_TICKS,
        }
    }
}

pub fn test_projects() -> Vec<TestProject> {
    let mut projects = built_in_instruments();
    projects.extend(filters());
    projects.extend(effects());
    projects.extend(custom_instruments());
    projects.push(TestProject::steady("advent26", advent26()));
    projects
}

fn built_in_instruments() -> Vec<TestProject> {
    let mut projects: Vec<TestProject> = (0..)
        .zip(BUILT_IN_NAMES)
        .map(|(instrument, name)| TestProject::steady(name, scale(instrument)))
        .collect();
    projects.push(TestProject::steady(
        "noise_transposed",
        transposed(scale(NOISE), 8),
    ));
    projects
}

fn filters() -> Vec<TestProject> {
    let filtered = |name, instrument, set: &dyn Fn(&mut Filters)| {
        let mut project = scale(instrument);
        set(project.phrase_mut(PhraseId::new(0)).filters_mut());
        TestProject::steady(name, project)
    };
    vec![
        filtered("noiz", NOISE, &|filters| filters.set_noiz(true)),
        filtered("noiz_dampen_2", NOISE, &|filters| {
            filters.set_noiz(true);
            filters.set_dampen(2);
        }),
        filtered("noise_dampen_1", NOISE, &|filters| filters.set_dampen(1)),
        filtered("noise_dampen_2", NOISE, &|filters| filters.set_dampen(2)),
        filtered("square_buzz", SQUARE, &|filters| filters.set_buzz(true)),
        filtered("saw_buzz", SAW, &|filters| filters.set_buzz(true)),
        filtered("saw_detune_1", SAW, &|filters| filters.set_detune(1)),
        filtered("saw_detune_2", SAW, &|filters| filters.set_detune(2)),
        filtered("triangle_detune_1", TRIANGLE, &|filters| {
            filters.set_detune(1)
        }),
        filtered("triangle_detune_2", TRIANGLE, &|filters| {
            filters.set_detune(2)
        }),
        filtered("saw_reverb", SAW, &|filters| filters.set_reverb(2)),
        filtered("saw_dampen_1", SAW, &|filters| filters.set_dampen(1)),
        filtered("saw_dampen_2", SAW, &|filters| filters.set_dampen(2)),
    ]
}

fn effects() -> Vec<TestProject> {
    let saw = |speed, pitches: &[u8], effect| playing(speed, &steps(pitches, SAW, effect));
    let fading: Vec<Step> = [24, 31, 36, 43]
        .into_iter()
        .flat_map(|pitch| [step(pitch, SAW, FADE_IN), step(pitch, SAW, FADE_OUT)])
        .collect();
    let on_the_triangle = [
        (24, NONE),
        (31, SLIDE),
        (36, VIBRATO),
        (36, DROP),
        (24, FADE_IN),
        (31, FADE_OUT),
        (24, FAST_ARPEGGIO),
        (28, FAST_ARPEGGIO),
    ]
    .map(|(pitch, effect)| step(pitch, TRIANGLE, effect));
    vec![
        TestProject::moving("slide", saw(16, &LEAPING, SLIDE)),
        TestProject::moving("vibrato", saw(24, &PITCHES, VIBRATO)),
        TestProject::moving("drop", saw(16, &PITCHES, DROP)),
        TestProject::moving("fades", playing(24, &fading)),
        TestProject::moving(
            "fast_arpeggio",
            saw(16, &[24, 29, 33, 40, 24, 29, 33, 40], FAST_ARPEGGIO),
        ),
        TestProject::moving(
            "slow_arpeggio",
            saw(16, &[24, 28, 31, 28, 24, 28, 31, 28], SLOW_ARPEGGIO),
        ),
        TestProject::moving(
            "noise_arpeggio",
            playing(
                16,
                &steps(&[24, 31, 36, 48, 24, 31, 36, 48], NOISE, FAST_ARPEGGIO),
            ),
        ),
        TestProject::moving("noiz_effects", noiz_effects()),
        TestProject::moving("triangle_effects", playing(16, &on_the_triangle)),
    ]
}

fn noiz_effects() -> Project {
    let on_noiz = [
        (24, NONE),
        (36, VIBRATO),
        (36, DROP),
        (43, DROP),
        (24, FADE_IN),
        (24, FADE_OUT),
        (24, FAST_ARPEGGIO),
        (48, FAST_ARPEGGIO),
    ]
    .map(|(pitch, effect)| step(pitch, NOISE, effect));
    let mut project = playing(16, &on_noiz);
    project
        .phrase_mut(PhraseId::new(0))
        .filters_mut()
        .set_noiz(true);
    project
}

fn custom_instruments() -> Vec<TestProject> {
    let drawn = WaveformInstrument {
        samples: std::array::from_fn(|index| {
            let turn = TAU * index as f32 / 64.0;
            ((turn.sin() + (5.0 * turn).sin()) * 50.0) as i8
        }),
        ..WaveformInstrument::default()
    };
    let waveform = |name, change: &dyn Fn(&mut WaveformInstrument)| {
        let mut sound = drawn.clone();
        change(&mut sound);
        let project = scale(CUSTOM);
        TestProject::steady(name, with_custom(project, InstrumentSound::Waveform(sound)))
    };
    let plucked = || SfxInstrument {
        steps: [
            (36, 3, 7),
            (24, 2, 6),
            (28, 2, 5),
            (31, 2, 4),
            (24, 0, 3),
            (24, 0, 2),
        ]
        .into_iter()
        .filter_map(|(pitch, instrument, volume)| Step::new(pitch, instrument, volume, NONE))
        .collect(),
        speed: 4,
        filters: Filters::default(),
        loop_start: 0,
        loop_end: 0,
    };
    let sfx = |name, pitches: &[u8], effect, sound| {
        let project = playing(32, &steps(pitches, CUSTOM, effect));
        TestProject::moving(name, with_custom(project, InstrumentSound::Sfx(sound)))
    };
    let looping = SfxInstrument {
        loop_start: 2,
        loop_end: 4,
        ..plucked()
    };
    let mut dampened = plucked();
    dampened.filters.set_dampen(2);
    vec![
        waveform("waveform", &|_| {}),
        waveform("waveform_bass", &|sound| sound.bass = true),
        waveform("waveform_filtered", &|sound| {
            sound.detune = 1;
            sound.dampen = 1;
        }),
        waveform("waveform_bass_filtered", &|sound| {
            sound.bass = true;
            sound.detune = 2;
            sound.dampen = 2;
        }),
        sfx("sfx", &PITCHES, NONE, plucked()),
        sfx("sfx_looping", &PITCHES, NONE, looping.clone()),
        sfx("sfx_dampen", &PITCHES, NONE, dampened),
        sfx("sfx_vibrato", &PITCHES, VIBRATO, plucked()),
        TestProject::moving(
            "sfx_transposed",
            transposed(
                with_custom(
                    playing(32, &steps(&PITCHES, CUSTOM, NONE)),
                    InstrumentSound::Sfx(looping.clone()),
                ),
                8,
            ),
        ),
        sfx("sfx_held", &[24, 24, 24, 36, 36, 36], NONE, plucked()),
        sfx("sfx_drop", &PITCHES, DROP, looping.clone()),
        TestProject::moving("sfx_after_vibrato", after_vibrato(looping.clone())),
        sfx("sfx_slide", &LEAPING, SLIDE, plucked()),
        sfx(
            "sfx_arpeggio",
            &[24, 29, 33, 40, 24, 29, 33, 40],
            FAST_ARPEGGIO,
            plucked(),
        ),
        sfx(
            "sfx_held_arpeggio",
            &[24, 24, 36, 36, 31, 31, 24, 24],
            FAST_ARPEGGIO,
            looping.clone(),
        ),
        TestProject::moving("sfx_long_note", beside_a_long_note(looping.clone())),
        TestProject::moving("sfx_held_into_loop", held_into_a_loop(looping)),
    ]
}

fn after_vibrato(sound: SfxInstrument) -> Project {
    let steps: Vec<Step> = [24, 31, 36]
        .into_iter()
        .flat_map(|pitch| [VIBRATO, NONE].map(|effect| step(pitch, CUSTOM, effect)))
        .collect();
    with_custom(playing(32, &steps), InstrumentSound::Sfx(sound))
}

fn beside_a_long_note(sound: SfxInstrument) -> Project {
    let mut long = steps(&[24, 29, 33, 40].repeat(4), CUSTOM, FAST_ARPEGGIO);
    long.extend([step(24, CUSTOM, NONE); 16]);
    with_custom(playing(32, &long), InstrumentSound::Sfx(sound))
}

fn held_into_a_loop(sound: SfxInstrument) -> Project {
    let held = [NONE, NONE, NONE, VIBRATO, NONE].map(|effect| step(31, CUSTOM, effect));
    let mut project = playing(20, &held);
    project.phrase_mut(PhraseId::new(0)).set_loop(1, 5);
    let longer = PhraseId::new(1);
    project.phrase_mut(longer).set_length(17);
    project.phrase_mut(longer).set_speed(20);
    *project.chain_mut(ChainId::new(1)).entry_mut(0) = Some(ChainEntry::new(longer));
    project.set_song_cell(0, 1, Some(ChainId::new(1)));
    with_custom(project, InstrumentSound::Sfx(sound))
}

fn advent26() -> Project {
    project_file::parse(include_str!("../../../../site/tunes/advent26/tune.ptrk")).unwrap()
}

fn transposed(mut project: Project, semitones: i32) -> Project {
    if let Some(entry) = project.chain_mut(ChainId::new(0)).entry_mut(0) {
        entry.set_transpose(semitones);
    }
    project
}

fn scale(instrument: u8) -> Project {
    playing(16, &steps(&PITCHES, instrument, NONE))
}

fn step(pitch: u8, instrument: u8, effect: u8) -> Step {
    Step::new(pitch, instrument, 5, effect).unwrap()
}

fn steps(pitches: &[u8], instrument: u8, effect: u8) -> Vec<Step> {
    pitches
        .iter()
        .map(|&pitch| step(pitch, instrument, effect))
        .collect()
}

fn playing(speed: i32, steps: &[Step]) -> Project {
    let mut project = project_playing(&[(0, steps)], &[[Some(0), None, None, None]]);
    let phrase = project.phrase_mut(PhraseId::new(0));
    phrase.set_length(steps.len() as i32);
    phrase.set_speed(speed);
    mark(&mut project, 0, STOP);
    project
}

fn with_custom(mut project: Project, sound: InstrumentSound) -> Project {
    project.set_custom_instrument(CUSTOM, Some(CustomInstrument { name: None, sound }));
    project
}
