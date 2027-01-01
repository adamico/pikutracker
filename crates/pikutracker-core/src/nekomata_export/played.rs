use super::filtered_instrument::FilteredInstrument;
use super::timing::steps_started;
use crate::project::{ChainRowPlace, Filters, Phrase, PhraseId, Project, SongPlace, TRACKS, Tune};
use crate::synth::INST_TRIANGLE;

#[derive(Clone, Copy, Debug)]
pub(super) struct PlayedEntry {
    pub(super) place: SongPlace,
    pub(super) phrase: PhraseId,
    pub(super) transpose: i8,
    pub(super) row_ticks: u32,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct PhrasePlay {
    pub(super) phrase: PhraseId,
    pub(super) transpose: i8,
    pub(super) ticks: u32,
}

impl PhrasePlay {
    pub(super) fn of_loose_phrase(project: &Project, id: PhraseId) -> Self {
        let phrase = project.phrase(id);
        let repeated_steps = phrase.phrase_loop().map_or(0, |repeats| repeats.len());
        Self {
            phrase: id,
            transpose: 0,
            ticks: phrase.ticks() + repeated_steps as u32 * u32::from(phrase.speed()),
        }
    }
}

impl PlayedEntry {
    pub(super) const fn play(self) -> PhrasePlay {
        PhrasePlay {
            phrase: self.phrase,
            transpose: self.transpose,
            ticks: self.row_ticks,
        }
    }
}

pub(super) fn chain_rows(
    project: &Project,
    song_row: usize,
) -> impl Iterator<Item = ChainRowPlace> {
    project
        .played_chain_rows(song_row)
        .map(move |entry| ChainRowPlace { song_row, entry })
}

pub(super) fn entry_on(
    project: &Project,
    chain_row: ChainRowPlace,
    track: usize,
) -> Option<PlayedEntry> {
    let entry = project.chain_row_entry(chain_row.song_row, track, chain_row.entry)?;
    Some(PlayedEntry {
        place: SongPlace {
            chain_row,
            track,
            step_index: 0,
        },
        phrase: entry.phrase(),
        transpose: entry.transpose(),
        row_ticks: project.chain_row_ticks(chain_row.song_row, chain_row.entry),
    })
}

pub(super) fn played_entries<'a>(
    project: &'a Project,
    tunes: &'a [Tune],
) -> impl Iterator<Item = PlayedEntry> + 'a {
    tunes
        .iter()
        .flat_map(|tune| tune.rows())
        .flat_map(move |song_row| chain_rows(project, song_row))
        .flat_map(move |chain_row| {
            (0..TRACKS).filter_map(move |track| entry_on(project, chain_row, track))
        })
}

pub(super) fn first_instrument_heard(
    project: &Project,
    phrase: &Phrase,
    steps: usize,
) -> Option<FilteredInstrument> {
    (0..steps.min(phrase.length()))
        .find_map(|index| FilteredInstrument::heard_at(project, phrase, index))
}

pub(super) fn spare_instrument(project: &Project, tunes: &[Tune]) -> FilteredInstrument {
    let in_the_song = played_entries(project, tunes).find_map(|played| {
        let phrase = project.phrase(played.phrase);
        let steps = steps_started(played.row_ticks, phrase.speed());
        first_instrument_heard(project, phrase, steps)
    });
    let in_a_loose_phrase = || {
        project.loose_phrases().into_iter().find_map(|phrase| {
            let phrase = project.phrase(phrase);
            first_instrument_heard(project, phrase, phrase.length())
        })
    };
    in_the_song.or_else(in_a_loose_phrase).unwrap_or_else(|| {
        FilteredInstrument::in_phrase(project, Filters::default(), INST_TRIANGLE)
    })
}
