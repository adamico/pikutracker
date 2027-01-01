mod nekomata_support;
mod picotron_support;
mod support;

use nekomata_support::log_items;
use nekomata_support::projects::{
    ARP_SLOW, DROP, NONE, SAW, SLIDE, beside_a_row_of, exported_in_app, looping, one_phrase,
    transposed,
};
use picotron_support::fill_steps;
use pikutracker_core::project::{
    ChainId, CustomInstrument, InstrumentSound, PhraseId, Project, SfxInstrument, Step,
    WaveformInstrument,
};

const LEAD: u8 = 8;
const BASS: u8 = 9;
const REVERB_LOSS: &str = "PHRASE 00 LOSES REVERB ENTER GO TO PHRASE";

fn step(pitch: u8, instrument: u8, effect: u8) -> Step {
    Step::new(pitch, instrument, 5, effect).unwrap()
}

fn with_instruments(mut project: Project, own_reverb: u8) -> Project {
    let wave = WaveformInstrument {
        samples: std::array::from_fn(|index| index as i8 * 2 - 64),
        reverb: own_reverb,
        ..WaveformInstrument::default()
    };
    let looped = SfxInstrument {
        steps: vec![step(24, SAW, NONE), step(28, SAW, NONE)],
        speed: 4,
        loop_end: 2,
        ..SfxInstrument::default()
    };
    for (instrument, sound) in [
        (LEAD, InstrumentSound::Waveform(wave)),
        (BASS, InstrumentSound::Sfx(looped)),
    ] {
        project.set_custom_instrument(instrument, Some(CustomInstrument { name: None, sound }));
    }
    project
}

fn losses(project: &Project) -> Vec<String> {
    log_items(&mut exported_in_app(project).0)
}

fn echoing(mut project: Project) -> Project {
    project
        .phrase_mut(PhraseId::new(0))
        .filters_mut()
        .set_reverb(2);
    with_instruments(project, 0)
}

#[test]
fn a_phrases_reverb_is_lost_only_where_the_tracker_plays_it() {
    let rest = Step::default();
    for instrument in [LEAD, BASS] {
        let held = one_phrase(
            16,
            &[step(24, instrument, NONE), step(31, instrument, NONE)],
        );
        assert_eq!(losses(&echoing(held.clone())), Vec::<String>::new());
        assert_eq!(
            losses(&echoing(looping(held.clone(), 0, 2))),
            Vec::<String>::new()
        );
        assert_eq!(
            losses(&echoing(beside_a_row_of(held, 16, 4))),
            [REVERB_LOSS]
        );

        let late = one_phrase(16, &[rest, step(24, instrument, NONE)]);
        assert_eq!(losses(&echoing(late.clone())), Vec::<String>::new());
        let repeated = beside_a_row_of(looping(late, 0, 2), 16, 4);
        assert_eq!(losses(&echoing(repeated)), [REVERB_LOSS]);

        let rests = one_phrase(16, &[step(24, instrument, NONE), rest]);
        assert_eq!(losses(&echoing(rests)), [REVERB_LOSS]);
    }
    let built_in = one_phrase(16, &[step(24, SAW, NONE), step(31, LEAD, NONE)]);
    assert_eq!(losses(&echoing(built_in)), [REVERB_LOSS]);
}

#[test]
fn an_instruments_own_reverb_is_not_its_phrases_loss() {
    let mut project = one_phrase(16, &[step(24, LEAD, NONE), step(31, LEAD, NONE)]);
    project
        .phrase_mut(PhraseId::new(0))
        .filters_mut()
        .set_reverb(2);

    assert_eq!(
        losses(&with_instruments(project, 1)),
        ["INSTRUMENT 8 LOSES REVERB ENTER GO TO INSTRUMENT"]
    );
}

#[test]
fn only_the_steps_transposed_too_far_are_losses_in_a_held_note() {
    let falling = [
        step(60, BASS, NONE),
        step(62, BASS, DROP),
        step(63, BASS, DROP),
    ];
    let project = transposed(one_phrase(16, &falling), 1);

    assert_eq!(
        losses(&with_instruments(project, 0)),
        ["PHRASE 00 STEP 02 IS SILENT, TRANSPOSED TOO FAR ENTER GO TO NOTE"]
    );
}

#[test]
fn an_arpeggio_pitch_too_far_is_a_loss_only_at_the_steps_that_reach_it() {
    let pitches = [24, 63, 24, 24];
    let arpeggio = |steps: std::ops::Range<usize>| {
        let steps: Vec<Step> = pitches
            .iter()
            .enumerate()
            .map(|(index, &pitch)| {
                if steps.contains(&index) {
                    step(pitch, BASS, ARP_SLOW)
                } else {
                    step(pitch, SAW, NONE)
                }
            })
            .collect();
        losses(&with_instruments(transposed(one_phrase(4, &steps), 1), 0))
    };

    assert_eq!(arpeggio(0..1), Vec::<String>::new());
    assert_eq!(
        arpeggio(0..4),
        ["PHRASE 00 STEP 01 IS SILENT, TRANSPOSED TOO FAR ENTER GO TO NOTE"]
    );
}

fn loose_loop(steps: &[Step]) -> Project {
    let mut project = one_phrase(16, &[step(24, SAW, NONE)]);
    let phrase = project.phrase_mut(PhraseId::new(5));
    fill_steps(phrase, steps);
    phrase.set_loop(0, steps.len() as i32);
    assert!(project.chain_mut(ChainId::new(0)).entry_mut(0).is_some());
    with_instruments(project, 0)
}

#[test]
fn a_slide_only_the_repeats_of_a_loose_phrase_play_is_a_loss() {
    let loss = ["PHRASE 05 STEP 00 LOSES ITS SLIDE ENTER GO TO NOTE"];
    let glides = [step(24, BASS, SLIDE), step(36, BASS, NONE)];
    let gets_quieter = [step(24, SAW, SLIDE), Step::new(24, SAW, 2, NONE).unwrap()];
    let steady = [step(24, SAW, SLIDE), step(36, SAW, NONE)];

    assert_eq!(losses(&loose_loop(&glides)), loss);
    assert_eq!(losses(&loose_loop(&gets_quieter)), loss);
    assert_eq!(losses(&loose_loop(&steady)), Vec::<String>::new());
}
