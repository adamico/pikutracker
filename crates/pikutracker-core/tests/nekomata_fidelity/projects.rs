use crate::nekomata_support::projects::{
    ARP_FAST, ARP_SLOW, DROP, FADE_IN, FADE_OUT, NOISE, NONE, SAW, SLIDE, SQUARE, TRIANGLE,
    VIBRATO, beside_a_row_of, looping, one_phrase, transposed,
};
use pikutracker_core::project::{
    CustomInstrument, Filters, InstrumentSound, PhraseId, Project, SfxInstrument, Step,
    WaveformInstrument,
};
use pikutracker_core::project_file;
use std::f32::consts::TAU;

const STEADY_WINDOW_TICKS: u32 = 16;
const MOVING_WINDOW_TICKS: u32 = 4;
const PITCHES: [u8; 8] = [12, 19, 24, 31, 36, 43, 48, 55];
const LEAPING: [u8; 8] = [24, 31, 24, 36, 43, 36, 48, 36];
const CUSTOM: u8 = 8;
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
    let saw = |speed, pitches: &[u8], effect| one_phrase(speed, &steps(pitches, SAW, effect));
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
        (24, ARP_FAST),
        (28, ARP_FAST),
    ]
    .map(|(pitch, effect)| step(pitch, TRIANGLE, effect));
    vec![
        TestProject::moving("slide", saw(16, &LEAPING, SLIDE)),
        TestProject::moving("vibrato", saw(24, &PITCHES, VIBRATO)),
        TestProject::moving("drop", saw(16, &PITCHES, DROP)),
        TestProject::moving("fades", one_phrase(24, &fading)),
        TestProject::moving(
            "fast_arpeggio",
            saw(16, &[24, 29, 33, 40, 24, 29, 33, 40], ARP_FAST),
        ),
        TestProject::moving(
            "slow_arpeggio",
            saw(16, &[24, 28, 31, 28, 24, 28, 31, 28], ARP_SLOW),
        ),
        TestProject::moving(
            "noise_arpeggio",
            one_phrase(
                16,
                &steps(&[24, 31, 36, 48, 24, 31, 36, 48], NOISE, ARP_FAST),
            ),
        ),
        TestProject::moving(
            "slide_after_drop",
            one_phrase(24, &[step(36, SAW, DROP), step(40, SAW, SLIDE)]),
        ),
        TestProject::moving("slide_volume", sliding_through_volumes(SAW, &LEAPING)),
        TestProject::moving(
            "loop_ends_on_rest",
            held_into_a_loop_ending_on(Step::default()),
        ),
        TestProject::moving(
            "loop_ends_elsewhere",
            held_into_a_loop_ending_on(Step::new(36, SAW, 2, NONE).unwrap()),
        ),
        TestProject::moving(
            "loop_ends_on_vibrato",
            held_into_a_loop_ending_on(step(24, SAW, VIBRATO)),
        ),
        TestProject::moving("noiz_effects", noiz_effects()),
        TestProject::moving("triangle_effects", one_phrase(16, &on_the_triangle)),
    ]
}

fn sliding_through_volumes(instrument: u8, pitches: &[u8]) -> Project {
    let volumes = [7, 1, 5, 0, 6, 2, 7, 3];
    let steps: Vec<Step> = pitches
        .iter()
        .zip(volumes)
        .map(|(&pitch, volume)| Step::new(pitch, instrument, volume, SLIDE).unwrap())
        .collect();
    one_phrase(24, &steps)
}

fn held_into_a_loop_ending_on(last: Step) -> Project {
    let held = step(24, SAW, NONE);
    beside_a_row_of(
        looping(one_phrase(12, &[held, held, held, last]), 1, 4),
        12,
        32,
    )
}

fn noiz_effects() -> Project {
    let on_noiz = [
        (24, NONE),
        (36, VIBRATO),
        (36, DROP),
        (43, DROP),
        (24, FADE_IN),
        (24, FADE_OUT),
        (24, ARP_FAST),
        (48, ARP_FAST),
    ]
    .map(|(pitch, effect)| step(pitch, NOISE, effect));
    let mut project = one_phrase(16, &on_noiz);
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
        let project = one_phrase(32, &steps(pitches, CUSTOM, effect));
        TestProject::moving(name, with_custom(project, InstrumentSound::Sfx(sound)))
    };
    let looping_pluck = SfxInstrument {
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
        sfx("sfx_looping", &PITCHES, NONE, looping_pluck.clone()),
        sfx("sfx_dampen", &PITCHES, NONE, dampened),
        sfx("sfx_vibrato", &PITCHES, VIBRATO, plucked()),
        TestProject::moving(
            "sfx_transposed",
            transposed(
                with_custom(
                    one_phrase(32, &steps(&PITCHES, CUSTOM, NONE)),
                    InstrumentSound::Sfx(looping_pluck.clone()),
                ),
                8,
            ),
        ),
        sfx("sfx_held", &[24, 24, 24, 36, 36, 36], NONE, plucked()),
        sfx("sfx_drop", &PITCHES, DROP, looping_pluck.clone()),
        TestProject::moving("sfx_after_vibrato", after_vibrato(looping_pluck.clone())),
        sfx("sfx_slide", &LEAPING, SLIDE, plucked()),
        TestProject::moving(
            "sfx_slide_volume",
            with_custom(
                sliding_through_volumes(CUSTOM, &[24; 8]),
                InstrumentSound::Sfx(looping_pluck.clone()),
            ),
        ),
        sfx(
            "sfx_arpeggio",
            &[24, 29, 33, 40, 24, 29, 33, 40],
            ARP_FAST,
            plucked(),
        ),
        sfx(
            "sfx_held_arpeggio",
            &[24, 24, 36, 36, 31, 31, 24, 24],
            ARP_FAST,
            looping_pluck.clone(),
        ),
        TestProject::moving("sfx_long_note", beside_a_long_note(looping_pluck.clone())),
        TestProject::moving("sfx_held_into_loop", held_into_a_loop(looping_pluck)),
    ]
}

fn after_vibrato(sound: SfxInstrument) -> Project {
    let steps: Vec<Step> = [24, 31, 36]
        .into_iter()
        .flat_map(|pitch| [VIBRATO, NONE].map(|effect| step(pitch, CUSTOM, effect)))
        .collect();
    with_custom(one_phrase(32, &steps), InstrumentSound::Sfx(sound))
}

fn beside_a_long_note(sound: SfxInstrument) -> Project {
    let mut long = steps(&[24, 29, 33, 40].repeat(4), CUSTOM, ARP_FAST);
    long.extend([step(24, CUSTOM, NONE); 16]);
    with_custom(one_phrase(32, &long), InstrumentSound::Sfx(sound))
}

fn held_into_a_loop(sound: SfxInstrument) -> Project {
    let held = [NONE, NONE, NONE, VIBRATO, NONE].map(|effect| step(31, CUSTOM, effect));
    let project = beside_a_row_of(looping(one_phrase(20, &held), 1, 5), 20, 17);
    with_custom(project, InstrumentSound::Sfx(sound))
}

fn advent26() -> Project {
    project_file::parse(include_str!("../../../../site/tunes/advent26/tune.ptrk")).unwrap()
}

fn scale(instrument: u8) -> Project {
    one_phrase(16, &steps(&PITCHES, instrument, NONE))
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

fn with_custom(mut project: Project, sound: InstrumentSound) -> Project {
    project.set_custom_instrument(CUSTOM, Some(CustomInstrument { name: None, sound }));
    project
}
