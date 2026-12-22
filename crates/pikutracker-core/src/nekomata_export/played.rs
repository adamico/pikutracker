use crate::project::{ChainRowPlace, PhraseId, Project, SongPlace, TRACKS, Tune};

#[derive(Clone, Copy, Debug)]
pub(super) struct PlayedEntry {
    pub(super) place: SongPlace,
    pub(super) phrase: PhraseId,
    pub(super) transpose: i8,
    pub(super) row_ticks: u32,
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
