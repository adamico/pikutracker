#[path = "../nekomata_support/mod.rs"]
mod nekomata_support;
#[path = "../picotron_support/mod.rs"]
mod picotron_support;
#[path = "../support/mod.rs"]
mod support;

mod comparing;
mod comparison;
mod limits;
mod projects;
mod spectrum;

use comparison::{Difference, difference};
use limits::{LIMITS, Limit};
use nekomata_support::exported;
use pikutracker_core::project::Project;
use pikutracker_core::synth::{SAMPLE_RATE, SAMPLES_PER_TICK};
use projects::{TestProject, test_projects};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use support::{render_song, wav};

const NEKOMATA_VARIABLE: &str = "PIKUTRACKER_NEKOMATA";
const MEASURED_VARIABLE: &str = "PIKUTRACKER_MEASURED_PROJECTS";
const GAMES: &str = concat!(env!("CARGO_TARGET_TMPDIR"), "/nekomata_fidelity");
const SONG: &str = "song";

fn limit_of(name: &str) -> Limit {
    LIMITS
        .iter()
        .find(|(limited, _)| *limited == name)
        .map_or_else(|| panic!("{name} has no limit"), |&(_, limit)| limit)
}

#[test]
fn every_test_project_has_one_limit() {
    let projects = test_projects();
    let names: BTreeSet<&str> = projects.iter().map(|project| project.name).collect();
    let limited: BTreeSet<&str> = LIMITS.iter().map(|&(name, _)| name).collect();
    assert_eq!(names, limited);
    assert_eq!(projects.len(), names.len());
    assert_eq!(LIMITS.len(), limited.len());
}

fn first_tune_ticks(project: &Project) -> u32 {
    let tune = project.tunes()[0];
    tune.rows()
        .flat_map(|row| {
            project
                .played_chain_rows(row)
                .map(move |chain_row| project.chain_row_ticks(row, chain_row))
        })
        .sum()
}

fn bounced(nekomata: &Path, game: &Path) -> wav::Recording {
    let output = Command::new(nekomata)
        .arg("bounce")
        .arg(game)
        .args(["--song", SONG])
        .output()
        .unwrap_or_else(|error| panic!("{}: {error}", nekomata.display()));
    assert!(
        output.status.success(),
        "{}: nekomata bounce failed\n{}{}",
        game.display(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let mix = game.join("bounces").join(SONG).join("mix.wav");
    let bytes = std::fs::read(&mix).unwrap_or_else(|error| panic!("{}: {error}", mix.display()));
    wav::read_mixed_down(&bytes).unwrap_or_else(|error| panic!("{}: {error}", mix.display()))
}

fn measured(nekomata: &Path, test: &TestProject) -> Difference {
    let game = Path::new(GAMES).join(test.name);
    if game.exists() {
        std::fs::remove_dir_all(&game).unwrap();
    }
    exported(&test.project).save_game_to(&game).unwrap();
    let samples = (first_tune_ticks(&test.project) * SAMPLES_PER_TICK) as usize;
    let tracker = wav::Recording {
        rate: SAMPLE_RATE,
        samples: render_song(test.project.clone(), samples),
    };
    std::fs::write(game.join("tracker.wav"), wav::bytes(&tracker.samples)).unwrap();
    let window_seconds = f64::from(test.window_ticks * SAMPLES_PER_TICK) / f64::from(SAMPLE_RATE);
    difference(&bounced(nekomata, &game), &tracker, window_seconds)
}

fn chosen_projects() -> Vec<TestProject> {
    let chosen = std::env::var(MEASURED_VARIABLE).unwrap_or_default();
    let chosen: Vec<&str> = chosen.split_whitespace().collect();
    let projects = test_projects();
    let names: Vec<&str> = projects.iter().map(|project| project.name).collect();
    for name in &chosen {
        assert!(
            names.contains(name),
            "no Project named {name}; there are {}",
            names.join(", ")
        );
    }
    projects
        .into_iter()
        .filter(|project| chosen.is_empty() || chosen.contains(&project.name))
        .collect()
}

#[test]
#[ignore = "run by scripts/measure-nekomata-export.sh"]
fn nekomata_export_sounds_like_the_tracker() {
    let nekomata = PathBuf::from(
        std::env::var_os(NEKOMATA_VARIABLE)
            .unwrap_or_else(|| panic!("{NEKOMATA_VARIABLE} names no nekomata")),
    );
    println!("\n{:<22} {:>8} {:>8}", "Project", "bands dB", "level dB");
    let mut problems = Vec::new();
    for test in chosen_projects() {
        let difference = measured(&nekomata, &test);
        let limit = limit_of(test.name);
        println!(
            "{:<22} {:>8.2} {:>+8.2}   {limit}",
            test.name, difference.bands_db, difference.level_db
        );
        problems.extend(
            limit
                .excesses(difference)
                .into_iter()
                .map(|excess| format!("{} is {excess}", test.name)),
        );
    }
    println!("\nThe bounces and the tracker's own sound are in {GAMES}");
    assert!(problems.is_empty(), "\n{}", problems.join("\n"));
}
