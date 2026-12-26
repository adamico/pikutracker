#![cfg(target_os = "linux")]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const RELEASE_FILES: [&str; 7] = [
    "CHANGELOG.md",
    "LICENSE-APACHE",
    "LICENSE-MIT",
    "PIKUTRACKER_MANUAL.md",
    "README.md",
    "THIRD_PARTY_LICENSES",
    "config.example.ron",
];

fn script(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../scripts")
        .join(name)
}

fn out_dir(name: &str) -> PathBuf {
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&out);
    out
}

fn package(out: &Path) {
    let windows_binary = out.with_extension("exe");
    fs::write(&windows_binary, "a Windows binary").unwrap();
    let linux_binary = env!("CARGO_BIN_EXE_pikutracker");
    let packaged = Command::new(script("package-release.sh"))
        .args([VERSION, out.to_str().unwrap()])
        .arg(format!("x86_64-linux={linux_binary}"))
        .arg(format!("x86_64-windows={}", windows_binary.display()))
        .arg(format!("macos={linux_binary}"))
        .output()
        .unwrap();
    assert!(packaged.status.success(), "{packaged:?}");
}

fn files_in(lister: &mut Command) -> Vec<String> {
    let listing = lister.output().unwrap();
    assert!(listing.status.success(), "{listing:?}");
    let mut files: Vec<String> = String::from_utf8(listing.stdout)
        .unwrap()
        .lines()
        .filter(|line| !line.ends_with('/'))
        .map(str::to_owned)
        .collect();
    files.sort();
    files
}

fn release_files_and(binary: &str, folder: &str) -> Vec<String> {
    let mut files: Vec<String> = RELEASE_FILES
        .iter()
        .chain([&binary])
        .map(|file| format!("{folder}/{file}"))
        .collect();
    files.sort();
    files
}

#[test]
fn the_linux_and_macos_archives_hold_the_binary_and_every_release_file() {
    let out = out_dir("archive-tar");
    package(&out);

    for platform in ["x86_64-linux", "macos"] {
        let name = format!("pikutracker-{VERSION}-{platform}");
        let files = files_in(
            Command::new("tar")
                .arg("-tzf")
                .arg(out.join(format!("{name}.tar.gz"))),
        );
        assert_eq!(files, release_files_and("pikutracker", &name));
    }
}

#[test]
fn the_windows_archive_is_a_zip_with_an_exe() {
    let out = out_dir("archive-zip");
    package(&out);

    let name = format!("pikutracker-{VERSION}-x86_64-windows");
    let files = files_in(
        Command::new("unzip")
            .arg("-Z1")
            .arg(out.join(format!("{name}.zip"))),
    );
    assert_eq!(files, release_files_and("pikutracker.exe", &name));
}

#[test]
fn sha256sums_verifies_every_archive() {
    let out = out_dir("archive-checksums");
    package(&out);

    let check = Command::new("sha256sum")
        .args(["--check", "SHA256SUMS"])
        .current_dir(&out)
        .output()
        .unwrap();
    assert!(check.status.success(), "{check:?}");
    assert_eq!(
        String::from_utf8(check.stdout).unwrap(),
        format!(
            "pikutracker-{VERSION}-macos.tar.gz: OK\n\
             pikutracker-{VERSION}-x86_64-linux.tar.gz: OK\n\
             pikutracker-{VERSION}-x86_64-windows.zip: OK\n"
        )
    );
}

fn release_notes(name: &str, changelog: &str) -> Output {
    let changelog_file = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    fs::write(&changelog_file, changelog).unwrap();
    Command::new(script("release-notes.sh"))
        .arg("0.2.0")
        .env("CHANGELOG", changelog_file)
        .output()
        .unwrap()
}

#[test]
fn release_notes_are_the_changelog_section_for_the_version() {
    let notes = release_notes(
        "notes.md",
        "# Changelog\n\n## 0.2.0\n\n- Something new.\n\n## 0.1.0\n\n- Older.\n",
    );

    assert!(notes.status.success(), "{notes:?}");
    assert_eq!(
        String::from_utf8(notes.stdout).unwrap().trim(),
        "- Something new."
    );
}

#[test]
fn a_version_without_a_changelog_section_is_refused() {
    let notes = release_notes("no-notes.md", "## Unreleased\n\n- Something new.\n");

    assert!(!notes.status.success());
    assert!(notes.stdout.is_empty());
}
