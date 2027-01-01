#![cfg(target_os = "linux")]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const CARGO: &str = r#"#!/usr/bin/env bash
echo "$PIKUTRACKER_NEKOMATA measures ${PIKUTRACKER_MEASURED_PROJECTS:-everything}" >"$CALLS"
"#;

struct Tools {
    folder: PathBuf,
}

impl Tools {
    fn new(name: &str) -> Self {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("measuring-{name}"));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        let tools = Self { folder };
        tools.install("cargo", CARGO);
        tools
    }

    fn install(&self, tool: &str, script: &str) {
        let path = self.folder.join(tool);
        fs::write(&path, script).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn with_version(self, version: &str) -> Self {
        self.install("engine", &format!("#!/bin/sh\necho '{version}'\n"));
        self
    }

    fn measure(&self, args: &[&str]) -> Output {
        let script = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../scripts/measure-nekomata-export.sh");
        let path = format!(
            "{}:{}",
            self.folder.display(),
            std::env::var("PATH").unwrap()
        );
        Command::new("bash")
            .arg(script)
            .args(args)
            .current_dir(&self.folder)
            .env("PATH", path)
            .env("CALLS", self.folder.join("calls"))
            .output()
            .unwrap()
    }

    fn calls(&self) -> String {
        fs::read_to_string(self.folder.join("calls")).unwrap_or_default()
    }

    fn assert_refused(&self, args: &[&str], reason: &str) {
        let measured = self.measure(args);
        assert!(!measured.status.success());
        let stderr = String::from_utf8_lossy(&measured.stderr).into_owned();
        assert!(stderr.contains(reason), "{stderr}");
        assert_eq!(self.calls(), "");
    }
}

#[test]
fn a_missing_nekomata_is_refused() {
    let tools = Tools::new("missing");
    tools.assert_refused(&["./engine"], "no nekomata binary at ./engine");
    tools.assert_refused(&[], "Usage");
}

#[test]
fn a_nekomata_that_cannot_bounce_a_song_is_refused() {
    for version in ["nekomata 4.2.9", "nekomata 3.9.0-dev"] {
        Tools::new("old")
            .with_version(version)
            .assert_refused(&["./engine"], &format!("{version} is too old"));
    }
}

#[test]
fn another_program_is_refused() {
    Tools::new("other")
        .with_version("pico8 0.2.7")
        .assert_refused(&["./engine"], "is not nekomata");
}

#[test]
fn a_nekomata_that_bounces_songs_measures_the_named_projects() {
    for version in ["nekomata 4.3.0", "nekomata 4.10.1", "nekomata 5.0.0-dev"] {
        let tools = Tools::new("new").with_version(version);
        let engine = tools.folder.join("engine");

        let everything = tools.measure(&["./engine"]);
        assert!(everything.status.success(), "{everything:?}");
        assert!(tools.calls().ends_with("engine measures everything\n"));

        tools.measure(&[engine.to_str().unwrap(), "saw", "noise"]);
        let expected = format!("{} measures saw noise\n", engine.display());
        assert_eq!(tools.calls(), expected);
    }
}
