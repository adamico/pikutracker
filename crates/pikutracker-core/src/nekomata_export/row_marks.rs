use super::lua::Lua;
use crate::project::{Project, SongRowMarks};

pub(super) fn of_chain_rows(project: &Project, song_row: usize, count: usize) -> Vec<SongRowMarks> {
    let marks = project.song_row_marks(song_row);
    let stop = project.song_row_after(song_row).is_none();
    (0..count)
        .map(|index| {
            let last = index + 1 == count;
            SongRowMarks {
                loop_start: index == 0 && marks.loop_start,
                loop_back: last && marks.loop_back && !stop,
                stop: last && stop,
            }
        })
        .collect()
}

pub(super) fn lua_fields(marks: SongRowMarks) -> impl Iterator<Item = (&'static str, Lua)> {
    [
        ("loop_start", marks.loop_start),
        ("loop_back", marks.loop_back),
        ("stop", marks.stop),
    ]
    .into_iter()
    .filter(|&(_, on)| on)
    .map(|(key, on)| (key, Lua::Bool(on)))
}
