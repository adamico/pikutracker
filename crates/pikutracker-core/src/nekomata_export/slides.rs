use super::filtered_instrument::FilteredInstrument;
use super::held_notes::Pass;
use super::sample_kind::SampleKind;
use super::volume_change::VolumeChange;
use crate::project::{Phrase, Project};
use crate::synth::{FX_SLIDE, MIDDLE_KEY};

pub(super) fn steps_losing_a_slide(
    project: &Project,
    phrase: &Phrase,
    transpose: i8,
    ticks: u32,
) -> Vec<usize> {
    let to_pitch = |index: usize| i16::from(phrase.step(index).pitch()) + i16::from(transpose);
    let repeats = ticks > phrase.ticks();
    (0..phrase.length())
        .filter(|&index| phrase.step(index).effect() == FX_SLIDE)
        .filter(|&index| {
            let kind = FilteredInstrument::heard_at(project, phrase, index)
                .and_then(|played| played.sample_kind(project));
            matches!(kind, Some(SampleKind::SfxInstrument(_)))
        })
        .filter(|&index| {
            let on_the_first_pass = index.checked_sub(1).map_or(MIDDLE_KEY, to_pitch);
            let on_a_repeat = phrase
                .phrase_loop()
                .filter(|steps| repeats && steps.start == index)
                .map(|steps| to_pitch(steps.end - 1));
            std::iter::once(on_the_first_pass)
                .chain(on_a_repeat)
                .any(|from_pitch| from_pitch != to_pitch(index))
        })
        .collect()
}

pub(super) fn loses_volume_on_repeats(phrase: &Phrase) -> bool {
    let starts_on_a_slide = phrase
        .phrase_loop()
        .is_some_and(|repeats| repeats.start == 0)
        && phrase.step(0).effect() == FX_SLIDE;
    let [first, repeat] =
        Pass::BOTH.map(|pass| VolumeChange::across(phrase.step(0), pass.volume_before(phrase, 0)));
    starts_on_a_slide && first != repeat
}
