use super::App;
use super::exporting::failure_summary;
use super::file_conversations::Asked;
use super::files::{FileRequest, UNTITLED, cannot_use, shown_name};
use super::key_hints::{LossHints, export_failure_hints, loss_hints};
use super::messages::{Location, LogItem, Report, Severity};
use super::panes::file_list::Purpose;
use super::picotron_exporting::refusal_report;
use crate::c64_export::{
    self, C64_SONG_EXTENSION, C64ExportError, C64Exported, C64Loss, C64Overflow,
    is_goattracker_song,
};
use crate::project::C64Target;
use crate::wording::counted_irregular;
use std::path::{Path, PathBuf};

const NOT_A_GOATTRACKER_SONG: &str = "NOT A GOATTRACKER SONG";

#[derive(Debug)]
pub(super) struct FinishedC64Export {
    report: Report,
}

fn loss_item(loss: &C64Loss, hints: &LossHints) -> LogItem {
    let hint = match loss {
        C64Loss::UnheardTrack { .. } | C64Loss::TooFast { .. } => &hints.go_to_phrase,
    };
    LogItem::new(Severity::Warning, loss.to_string())
        .with_hint(hint)
        .in_place(Location::Step(loss.place()))
}

impl App {
    pub(super) fn c64_export(&mut self) {
        let Some(target) = self.project.c64_target() else {
            self.browse(Purpose::C64Target);
            return;
        };
        let path = self.target_cart_path(&target.path);
        self.export_c64_song(path, Asked::C64Writing);
    }

    fn export_c64_song(&mut self, path: PathBuf, asked: fn(FinishedC64Export) -> Asked) {
        match c64_export::export(&self.project, &self.c64_song_name()) {
            Ok(exported) => {
                let report = self.c64_export_report(&path, &exported);
                self.files.ask(
                    FileRequest::WriteBytes {
                        path,
                        contents: exported.song_bytes,
                    },
                    asked(FinishedC64Export { report }),
                );
            }
            Err(C64ExportError::Refused(failures)) => {
                self.overlays.close_file_list();
                let hints = export_failure_hints(self.keyboard.keymap());
                self.report(refusal_report(&failures, &hints));
            }
            Err(C64ExportError::TooBig(overflows)) => {
                self.overlays.close_file_list();
                let report = self.too_big_report(&overflows);
                self.report(report);
            }
        }
    }

    fn too_big_report(&self, overflows: &[C64Overflow]) -> Report {
        let keymap = self.keyboard.keymap();
        let (song_hints, phrase_hints) = (export_failure_hints(keymap), loss_hints(keymap));
        let items = overflows
            .iter()
            .map(|overflow| {
                let item = LogItem::new(Severity::Failure, overflow.to_string());
                match *overflow {
                    C64Overflow::Tunes {
                        first_row_left_out: song_row,
                        ..
                    }
                    | C64Overflow::OrderlistSteps {
                        first_row: song_row,
                        ..
                    } => item
                        .with_hint(&song_hints.go_to_song)
                        .in_place(Location::SongCell { song_row, track: 0 }),
                    C64Overflow::PatternRows { place, .. }
                    | C64Overflow::PackedBytes { place, .. } => item
                        .with_hint(&phrase_hints.go_to_phrase)
                        .in_place(Location::Step(place)),
                    C64Overflow::Patterns { .. } | C64Overflow::TableRows { .. } => item,
                }
            })
            .collect();
        Report::failure(failure_summary(overflows.len())).with_items(items)
    }

    fn c64_export_report(&self, path: &Path, exported: &C64Exported) -> Report {
        let written = format!("EXPORTED TO {}", shown_name(path));
        if exported.losses.is_empty() {
            return Report::info(format!("{written}."));
        }
        let hints = loss_hints(self.keyboard.keymap());
        let items = exported
            .losses
            .iter()
            .map(|loss| loss_item(loss, &hints))
            .collect();
        Report::warning(format!(
            "{written}: {}.",
            counted_irregular(exported.losses.len(), "LOSS", "LOSSES")
        ))
        .with_items(items)
    }

    fn c64_song_name(&self) -> String {
        self.project_path
            .as_deref()
            .and_then(Path::file_stem)
            .map_or_else(
                || UNTITLED.to_owned(),
                |stem| stem.to_string_lossy().into_owned(),
            )
    }

    pub(super) fn finish_writing_c64_song(&mut self, finished: FinishedC64Export) {
        self.report(finished.report);
    }

    pub(super) fn new_c64_song_name(&self) -> String {
        self.project_path
            .as_deref()
            .and_then(Path::file_stem)
            .map_or_else(String::new, |stem| {
                format!("{}{C64_SONG_EXTENSION}", stem.to_string_lossy())
            })
    }

    pub(super) fn make_new_c64_song(&mut self, path: PathBuf) {
        self.export_c64_song(path, Asked::MakingC64Song);
    }

    pub(super) fn finish_making_c64_song(&mut self, path: &Path, finished: FinishedC64Export) {
        self.adopt_c64_target(path);
        self.finish_writing_c64_song(finished);
    }

    pub(super) fn pick_c64_song(&mut self, path: PathBuf) {
        self.files
            .ask(FileRequest::ReadBytes { path }, Asked::PickingC64Song);
    }

    pub(super) fn finish_picking_c64_song(&mut self, path: PathBuf, contents: &[u8]) {
        if !is_goattracker_song(contents) {
            self.overlays.close_file_list();
            self.report(Report::failure(cannot_use(&path, NOT_A_GOATTRACKER_SONG)));
            return;
        }
        self.adopt_c64_target(&path);
        self.export_c64_song(path, Asked::C64Writing);
    }

    fn adopt_c64_target(&mut self, path: &Path) {
        self.overlays.close_file_list();
        self.project.set_c64_target(Some(C64Target {
            path: self.path_from_project(path),
        }));
    }
}
