#![cfg(target_os = "linux")]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const CHANGELOG: &str =
    "# Changelog\n\n## Unreleased\n\n- Something new.\n\n## 0.1.0\n\n- First.\n";
const CARGO: &str = r#"#!/usr/bin/env bash
echo "cargo $*" >>"$CALLS"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml)
case $1 in
    update) echo "lock $version" >Cargo.lock ;;
    about) echo "notices $version" >"${@: -1}" ;;
    test) [[ -z ${FAILING_TESTS:-} ]] ;;
esac
"#;
const GH: &str = r#"#!/usr/bin/env bash
echo "gh $*" >>"$CALLS"
case "$1 $2" in
    "run list") echo 42 ;;
    "run watch") [[ -z ${FAILING_RUN:-} ]] ;;
esac
"#;

struct Clone {
    root: PathBuf,
}

impl Clone {
    fn new(name: &str) -> Self {
        let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("release-{name}"));
        let _ = fs::remove_dir_all(&root);
        let clone = Self { root };
        fs::create_dir_all(clone.work().join("scripts")).unwrap();
        fs::create_dir_all(clone.work().join("crates")).unwrap();
        fs::create_dir_all(clone.root.join("bin")).unwrap();
        for (tool, script) in [
            ("cargo", CARGO),
            ("gh", GH),
            ("cargo-deny", ""),
            ("cargo-about", ""),
        ] {
            let path = clone.root.join("bin").join(tool);
            fs::write(&path, script).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        }
        for script in ["release.sh", "check-no-comments.py"] {
            let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts");
            fs::copy(
                source.join(script),
                clone.work().join("scripts").join(script),
            )
            .unwrap();
        }
        clone.write("Cargo.toml", "[workspace.package]\nversion = \"0.1.0\"\n");
        clone.write("Cargo.lock", "lock 0.1.0\n");
        clone.write("THIRD_PARTY_LICENSES", "notices 0.1.0\n");
        clone.write("CHANGELOG.md", CHANGELOG);
        clone.git(&["init", "--quiet", "--initial-branch=main"]);
        clone.git(&["init", "--quiet", "--bare", "../origin.git"]);
        clone.git(&["remote", "add", "origin", "../origin.git"]);
        clone.commit_all("Something new");
        clone.git(&["tag", "v0.1.0"]);
        clone.git(&["push", "--quiet", "origin", "main", "v0.1.0"]);
        clone
    }

    fn work(&self) -> PathBuf {
        self.root.join("work")
    }

    fn write(&self, file: &str, contents: &str) {
        fs::write(self.work().join(file), contents).unwrap();
    }

    fn command(&self, program: &str) -> Command {
        let mut command = Command::new(program);
        command.current_dir(self.work());
        for role in ["AUTHOR", "COMMITTER"] {
            command.env(format!("GIT_{role}_NAME"), "Tester");
            command.env(format!("GIT_{role}_EMAIL"), "tester@example.com");
        }
        command
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null");
        command
    }

    fn git(&self, args: &[&str]) -> String {
        let output = self.command("git").args(args).output().unwrap();
        assert!(output.status.success(), "git {args:?}: {output:?}");
        String::from_utf8(output.stdout).unwrap()
    }

    fn commit_all(&self, message: &str) {
        self.git(&["add", "."]);
        self.git(&["commit", "--quiet", "--message", message]);
    }

    fn release(&self, version: &str, failure: Option<&str>) -> Output {
        let path = format!(
            "{}:{}",
            self.root.join("bin").display(),
            std::env::var("PATH").unwrap()
        );
        let mut command = self.command("bash");
        command
            .args(["scripts/release.sh", version])
            .env("PATH", path)
            .env("CALLS", self.root.join("calls"));
        if let Some(failure) = failure {
            command.env(failure, "1");
        }
        command.output().unwrap()
    }

    fn calls(&self) -> String {
        fs::read_to_string(self.root.join("calls")).unwrap_or_default()
    }

    fn origin_refs(&self) -> String {
        self.git(&["ls-remote", "origin"])
    }

    fn assert_refused(&self, version: &str, failure: Option<&str>, reason: &str) {
        let refs = self.origin_refs();
        let head = self.git(&["rev-parse", "HEAD"]);
        let status = self.git(&["status", "--porcelain"]);

        let released = self.release(version, failure);

        assert!(!released.status.success());
        let stderr = String::from_utf8_lossy(&released.stderr).into_owned();
        assert!(stderr.contains(reason), "{stderr}");
        assert_eq!(self.origin_refs(), refs);
        assert_eq!(self.git(&["rev-parse", "HEAD"]), head);
        assert_eq!(self.git(&["status", "--porcelain"]), status);
        assert_eq!(self.git(&["tag", "--list"]), "v0.1.0\n");
        assert!(!self.calls().contains("gh release"));
    }
}

#[test]
fn a_release_tags_the_version_and_moves_main_to_the_next_one() {
    let clone = Clone::new("whole");
    let released = clone.release("0.2.0", None);
    assert!(released.status.success(), "{released:?}");

    let at = |place: &str| clone.git(&["show", place]);
    assert_eq!(
        clone.git(&["log", "--format=%s", "origin/main"]),
        "Start 0.3.0-dev\nRelease 0.2.0\nSomething new\n"
    );
    assert_eq!(
        clone.git(&["rev-parse", "v0.2.0^{commit}"]),
        clone.git(&["rev-parse", "origin/main^"])
    );
    assert!(clone.origin_refs().contains("refs/tags/v0.2.0"));
    assert!(at("v0.2.0:Cargo.toml").contains("version = \"0.2.0\""));
    assert_eq!(at("v0.2.0:Cargo.lock"), "lock 0.2.0\n");
    assert_eq!(at("v0.2.0:THIRD_PARTY_LICENSES"), "notices 0.2.0\n");
    assert_eq!(
        at("v0.2.0:CHANGELOG.md"),
        CHANGELOG.replace("Unreleased", "0.2.0")
    );
    assert!(at("origin/main:Cargo.toml").contains("version = \"0.3.0-dev\""));
    assert_eq!(at("origin/main:Cargo.lock"), "lock 0.3.0-dev\n");
    assert_eq!(
        at("origin/main:THIRD_PARTY_LICENSES"),
        "notices 0.3.0-dev\n"
    );
    assert_eq!(
        at("origin/main:CHANGELOG.md"),
        CHANGELOG.replace("Unreleased", "Unreleased\n\n## 0.2.0")
    );
    assert!(
        clone
            .calls()
            .ends_with("gh release edit v0.2.0 --draft=false --latest\n")
    );
}

#[test]
fn a_failed_check_undoes_the_release() {
    Clone::new("failed-check").assert_refused("0.2.0", Some("FAILING_TESTS"), "Nothing was pushed");
}

#[test]
fn a_refused_push_undoes_the_release() {
    let clone = Clone::new("refused-push");
    let hook = clone.root.join("origin.git/hooks/pre-receive");
    fs::write(&hook, "#!/bin/sh\nexit 1\n").unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();

    clone.assert_refused("0.2.0", None, "Nothing was pushed");
}

#[test]
fn a_failed_release_run_publishes_nothing() {
    let clone = Clone::new("failed-run");
    let released = clone.release("0.2.0", Some("FAILING_RUN"));

    assert!(!released.status.success());
    let stderr = String::from_utf8_lossy(&released.stderr).into_owned();
    assert!(
        stderr.contains("v0.2.0 is pushed but not published"),
        "{stderr}"
    );
    assert!(!clone.calls().contains("gh release"));
}

#[test]
fn a_version_that_is_not_newer_is_refused() {
    let clone = Clone::new("old-version");
    clone.assert_refused("0.1.0", None, "v0.1.0 already exists");
    clone.assert_refused("0.0.9", None, "lower than the latest release");
    clone.assert_refused("0.2", None, "usage");
}

#[test]
fn an_empty_unreleased_section_is_refused() {
    let clone = Clone::new("no-entries");
    clone.write("CHANGELOG.md", "## Unreleased\n\n## 0.1.0\n\n- First.\n");
    clone.commit_all("Empty the changelog");
    clone.git(&["push", "--quiet", "origin", "main"]);

    clone.assert_refused("0.2.0", None, "no entries");
}

#[test]
fn only_a_clean_main_level_with_origin_is_released() {
    let clone = Clone::new("unready");
    clone.write("notes.txt", "draft\n");
    clone.assert_refused("0.2.0", None, "uncommitted changes");

    clone.commit_all("Add notes");
    clone.assert_refused("0.2.0", None, "differs from origin/main");

    clone.git(&["switch", "--quiet", "--create", "topic"]);
    clone.assert_refused("0.2.0", None, "switch to main");
}
