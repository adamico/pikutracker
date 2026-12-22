use crate::project::{Project, TRACKS, Tune};
use crate::synth::{SAMPLE_RATE, SAMPLES_PER_TICK};
use std::collections::BTreeMap;

const SECONDS_PER_MINUTE: f64 = 60.0;
const STEPS_PER_BEAT_AT_THE_COMMON_SPEED: f64 = 4.0;

#[derive(Clone, Copy, Debug)]
pub(super) struct Tempo {
    common_speed: u8,
}

impl Tempo {
    pub(super) fn for_song(project: &Project, tunes: &[Tune]) -> Self {
        Self::for_steps_played(steps_played(project, tunes))
    }

    pub(super) fn for_phrase(speed: u8) -> Self {
        Self {
            common_speed: speed,
        }
    }

    fn for_steps_played(played: impl IntoIterator<Item = (u8, usize)>) -> Self {
        let mut counts: BTreeMap<u8, usize> = BTreeMap::new();
        for (speed, steps) in played {
            *counts.entry(speed).or_default() += steps;
        }
        let common_speed = counts
            .iter()
            .max_by_key(|&(&speed, &count)| (count, std::cmp::Reverse(speed)))
            .map_or(1, |(&speed, _)| speed);
        Self { common_speed }
    }

    pub(super) fn bpm(self) -> f64 {
        let ticks_per_second = f64::from(SAMPLE_RATE) / f64::from(SAMPLES_PER_TICK);
        SECONDS_PER_MINUTE * ticks_per_second
            / (STEPS_PER_BEAT_AT_THE_COMMON_SPEED * f64::from(self.common_speed))
    }

    pub(super) fn steps_per_beat(self, speed: u8) -> f64 {
        STEPS_PER_BEAT_AT_THE_COMMON_SPEED * f64::from(self.common_speed) / f64::from(speed)
    }
}

fn steps_played<'a>(
    project: &'a Project,
    tunes: &'a [Tune],
) -> impl Iterator<Item = (u8, usize)> + 'a {
    tunes
        .iter()
        .flat_map(|tune| tune.rows())
        .flat_map(move |song_row| {
            project
                .played_chain_rows(song_row)
                .flat_map(move |chain_row| {
                    let row_ticks = project.chain_row_ticks(song_row, chain_row);
                    (0..TRACKS).filter_map(move |track| {
                        let entry = project.chain_row_entry(song_row, track, chain_row)?;
                        let phrase = project.phrase(entry.phrase());
                        let speed = phrase.speed();
                        let steps = if phrase.loops() {
                            row_ticks.div_ceil(u32::from(speed)) as usize
                        } else {
                            phrase.length()
                        };
                        Some((speed, steps))
                    })
                })
        })
}
