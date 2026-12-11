mod c64_support;
mod picotron_support;
mod support;

use c64_support::exported_song;
use picotron_support::{mark, note, project_playing};
use pikutracker_core::project::SongRowMarks;

const STOP: SongRowMarks = SongRowMarks {
    loop_start: false,
    loop_back: false,
    stop: true,
};

#[test]
fn each_tune_is_one_subtune_in_song_order() {
    let mut project = project_playing(
        &[
            (0, &[note(12, 0, 5)]),
            (1, &[note(14, 0, 5)]),
            (2, &[note(16, 0, 5)]),
        ],
        &[
            [Some(0), None, None, None],
            [Some(1), None, None, None],
            [None, None, None, None],
            [Some(2), None, None, None],
        ],
    );
    mark(&mut project, 0, STOP);

    let song = exported_song(project);

    let first_notes: Vec<u8> = (0..song.subtunes.len())
        .map(|subtune| song.voice_patterns(subtune, 0)[0][0].note)
        .collect();
    assert_eq!(first_notes, [0x84, 0x86, 0x88]);
}
