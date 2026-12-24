mod ogg;

use crate::player::{AudioRequest, PlayId, PlayTarget, Player, step_samples};
use crate::project::{Phrase, PhraseId, Project, SONG_ROWS, SongRowMarks, TRACKS, Tune};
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
    let tunes = project
        .tunes()
        .into_iter()
        .map(|tune| tune_file(project, tune, project_stem));
    let loose_phrases = project
        .loose_phrases()
        .into_iter()
        .map(|phrase| loose_phrase_file(project, phrase, project_stem));
    tunes.chain(loose_phrases).collect()
}

fn tune_file(project: &Project, tune: Tune, project_stem: &str) -> AudioFile {
    let samples = rendered(
        played_straight_through(project, tune),
        PlayTarget::Song { from_row: 0 },
        rows_samples(project, tune.rows()),
    );
    AudioFile {
        name: format!(
            "{project_stem}_{}{AUDIO_EXTENSION}",
            project.numbered_tune_name(tune)
        ),
        contents: ogg::encode(&samples, tune_loop_samples(project, tune)),
    }
}

fn loose_phrase_file(project: &Project, id: PhraseId, project_stem: &str) -> AudioFile {
    let phrase = project.phrase(id);
    let samples = rendered(
        project.clone(),
        PlayTarget::Phrase {
            phrase: id,
            transpose: 0,
            from_step: 0,
        },
        ticks_samples(phrase.ticks()),
    );
    AudioFile {
        name: format!("{project_stem}_sfx_{:02X}{AUDIO_EXTENSION}", id.number()),
        contents: ogg::encode(&samples, phrase_loop_samples(phrase)),
    }
}

fn rendered(project: Project, target: PlayTarget, samples: usize) -> Vec<f32> {
    let mut player = Player::new();
    player.handle(AudioRequest::Play {
        play: PlayId::FIRST,
        project: Arc::new(project),
        target,
    });
    player.render(samples)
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

fn tune_loop_samples(project: &Project, tune: Tune) -> Option<Range<usize>> {
    let row_looped_to = project.song_row_after(tune.last_row())?;
    let start = rows_samples(project, tune.first_row()..row_looped_to);
    Some(start..rows_samples(project, tune.rows()))
}

fn phrase_loop_samples(phrase: &Phrase) -> Option<Range<usize>> {
    let step_samples = step_samples(phrase);
    let steps = phrase.phrase_loop()?;
    Some(steps.start * step_samples..steps.end * step_samples)
}

fn rows_samples(project: &Project, rows: impl Iterator<Item = usize>) -> usize {
    let ticks = rows
        .flat_map(|row| {
            project
                .played_chain_rows(row)
                .map(move |chain_row| project.chain_row_ticks(row, chain_row))
        })
        .sum();
    ticks_samples(ticks)
}

fn ticks_samples(ticks: u32) -> usize {
    ticks as usize * SAMPLES_PER_TICK as usize
}
