use super::filtered_instrument::FilteredInstrument;
use super::instruments;
use super::song::Cut;
use crate::project::{PhraseId, Project};

const TUNE_LIST_SUFFIX: &str = "_tunes";
const SAFE_STAND_IN: char = '_';
const CUT_TO_NEKOMATA_STEPS_INFIX: &str = "_c";
const CUT_TO_TICKS_INFIX: &str = "_t";
const TRANSPOSED_UP_INFIX: &str = "_p";
const TRANSPOSED_DOWN_INFIX: &str = "_m";
const FALLBACK_PREFIX: &str = "x";
const MAX_NEKOMATA_NAME_LEN: usize = 8;
pub(super) const MOST_STEPS_IN_A_CUT_NAME: usize = 999;

pub fn file_prefix(project_stem: &str) -> String {
    project_stem
        .to_lowercase()
        .chars()
        .map(|ch| {
            if ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == SAFE_STAND_IN {
                ch
            } else {
                SAFE_STAND_IN
            }
        })
        .collect()
}

pub(super) fn tune_list_name(prefix: &str) -> String {
    format!("{prefix}{TUNE_LIST_SUFFIX}")
}

pub(super) fn loose_phrase_song_name(prefix: &str, phrase: PhraseId) -> String {
    format!("{prefix}_{}", phrase_name(phrase))
}

pub(super) fn instrument_file_name(
    prefix: &str,
    project: &Project,
    instrument: FilteredInstrument,
) -> String {
    format!("{prefix}_{}", instruments::file_key(project, instrument))
}

pub(super) fn sample_name(prefix: &str, project: &Project, sampled: FilteredInstrument) -> String {
    instrument_file_name(prefix, project, sampled)
}

pub(super) fn phrase_name(phrase: PhraseId) -> String {
    format!("p{:02x}", phrase.number())
}

pub(super) fn phrase_copy_name(phrase: PhraseId, cut: Option<Cut>) -> String {
    let name = phrase_name(phrase);
    match cut {
        Some(Cut::ToNekomataSteps(steps)) => format!("{name}{CUT_TO_NEKOMATA_STEPS_INFIX}{steps}"),
        Some(Cut::ToTicks(ticks)) => format!("{name}{CUT_TO_TICKS_INFIX}{ticks}"),
        None => name,
    }
}

pub(super) fn transposed_name(phrase: &str, transpose: i8) -> Option<String> {
    let name = match transpose {
        0 => phrase.to_owned(),
        up if up > 0 => format!("{phrase}{TRANSPOSED_UP_INFIX}{up}"),
        down => format!("{phrase}{TRANSPOSED_DOWN_INFIX}{}", down.unsigned_abs()),
    };
    (name.len() <= MAX_NEKOMATA_NAME_LEN).then_some(name)
}

pub(super) fn fallback_name(number: usize) -> String {
    format!("{FALLBACK_PREFIX}{number}")
}

pub(super) fn default_tune_name(number: usize) -> String {
    format!("tune{number:02}")
}
