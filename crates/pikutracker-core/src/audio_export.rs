mod ogg;

use crate::player::{AudioRequest, PlayId, PlayTarget, Player};
use crate::project::{Project, Tune};
use crate::synth::SAMPLES_PER_TICK;
use std::sync::Arc;

const AUDIO_EXTENSION: &str = ".ogg";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AudioFile {
    pub name: String,
    pub contents: Vec<u8>,
}

pub fn export(project: &Project, project_stem: &str) -> Vec<AudioFile> {
    let project = Arc::new(project.clone());
    project
        .tunes()
        .into_iter()
        .map(|tune| AudioFile {
            name: format!(
                "{project_stem}_{}{AUDIO_EXTENSION}",
                project.numbered_tune_name(tune)
            ),
            contents: ogg::encode(&rendered(&project, tune)),
        })
        .collect()
}

fn rendered(project: &Arc<Project>, tune: Tune) -> Vec<f32> {
    let mut player = Player::new();
    player.handle(AudioRequest::Play {
        play: PlayId::FIRST,
        project: Arc::clone(project),
        target: PlayTarget::Song {
            from_row: tune.first_row(),
        },
    });
    let ticks = tune_ticks(project, tune);
    player.render(ticks as usize * SAMPLES_PER_TICK as usize)
}

fn tune_ticks(project: &Project, tune: Tune) -> u32 {
    tune.rows()
        .flat_map(|row| {
            project
                .played_chain_rows(row)
                .map(move |chain_row| project.chain_row_ticks(row, chain_row))
        })
        .sum()
}
