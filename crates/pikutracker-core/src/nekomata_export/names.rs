use super::instruments;
use crate::project::{PhraseId, Project};

const TUNE_LIST_SUFFIX: &str = "_tunes";
const SAFE_STAND_IN: char = '_';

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

pub(super) fn instrument_file_name(prefix: &str, project: &Project, instrument: u8) -> String {
    format!("{prefix}_{}", instruments::file_key(project, instrument))
}

pub(super) fn phrase_name(phrase: PhraseId) -> String {
    format!("p{:02x}", phrase.number())
}

pub(super) fn default_tune_name(number: usize) -> String {
    format!("tune{number:02}")
}
