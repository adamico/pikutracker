mod ogg;

use crate::player::{AudioRequest, PlayId, PlayTarget, Player};
use crate::project::{Project, SONG_ROWS, SongRowMarks, TRACKS, Tune};
use crate::synth::SAMPLES_PER_TICK;
use std::ops::Range;
use std::sync::Arc;

const AUDIO_EXTENSION: &str = ".ogg";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AudioFile {
    pub name: String,
    pub contents: Vec<u8>,
}

pub fn export(project: &Project, project_stem: &str) -> Vec<AudioFile> {
    project
        .tunes()
        .into_iter()
        .map(|tune| AudioFile {
            name: format!(
                "{project_stem}_{}{AUDIO_EXTENSION}",
                project.numbered_tune_name(tune)
            ),
            contents: ogg::encode(&rendered(project, tune), loop_samples(project, tune)),
        })
        .collect()
}

fn rendered(project: &Project, tune: Tune) -> Vec<f32> {
    let mut player = Player::new();
    player.handle(AudioRequest::Play {
        play: PlayId::FIRST,
        project: Arc::new(played_straight_through(project, tune)),
        target: PlayTarget::Song { from_row: 0 },
    });
    player.render(rows_samples(project, tune.rows()))
}

fn played_straight_through(project: &Project, tune: Tune) -> Project {
    let mut straight = project.clone();
    let mut played = tune.rows().filter(|&row| !project.song_row_is_empty(row));
    for straight_row in 0..SONG_ROWS {
        let row = played.next();
        for track in 0..TRACKS {
            let chain = row.and_then(|row| project.song_cell(row, track));
            straight.set_song_cell(straight_row, track, chain);
        }
        straight.set_song_row_marks(straight_row, SongRowMarks::default());
    }
    straight
}

fn loop_samples(project: &Project, tune: Tune) -> Option<Range<usize>> {
    let loop_row = project.song_row_after(tune.last_row())?;
    let start = rows_samples(project, tune.first_row()..loop_row);
    Some(start..rows_samples(project, tune.rows()))
}

fn rows_samples(project: &Project, rows: impl Iterator<Item = usize>) -> usize {
    let ticks: u32 = rows
        .flat_map(|row| {
            project
                .played_chain_rows(row)
                .map(move |chain_row| project.chain_row_ticks(row, chain_row))
        })
        .sum();
    ticks as usize * SAMPLES_PER_TICK as usize
}
