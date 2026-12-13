use super::App;
use super::exporting::failure_summary;
use super::file_conversations::Asked;
use super::files::{Accepted, EXISTS, FileRequest, OVERWRITE, UNTITLED, cannot_use, shown_name};
use super::key_hints::{LossHints, export_failure_hints, loss_hints};
use super::messages::{Location, LogItem, Report, Severity};
use super::panes::file_list::Purpose;
use super::picotron_exporting::refusal_report;
use crate::c64_export::{
    self, C64ExportError, C64Exported, C64Loss, C64Overflow, c64_target_hash, is_goattracker_song,
};
use crate::project::C64Target;
use crate::wording::counted_irregular;
use std::path::{Path, PathBuf};

const NOT_A_GOATTRACKER_SONG: &str = "NOT A GOATTRACKER SONG";
const CHANGED: &str = "CHANGED";

#[derive(Debug)]
pub(super) struct PendingC64Export {
    path: PathBuf,
    exported: C64Exported,
}

#[derive(Debug)]
pub(super) struct FinishedC64Export {
    hash: String,
    report: Report,
}

fn loss_item(loss: &C64Loss, hints: &LossHints) -> LogItem {
    let item = LogItem::new(Severity::Warning, loss.to_string());
    match loss {
        C64Loss::CustomInstrument { instrument, .. } => item
            .with_hint(&hints.go_to_instrument)
            .in_place(Location::Instrument(*instrument)),
        C64Loss::UnheardTrack { .. } | C64Loss::TooFast { .. } | C64Loss::Filters { .. } => item
            .with_hint(&hints.go_to_phrase)
            .in_place(Location::Step(loss.place())),
        C64Loss::Effects { .. }
        | C64Loss::HeldVolumes { .. }
        | C64Loss::SubstitutedInstrument { .. }
        | C64Loss::FoldedVolume { .. } => item
            .with_hint(&hints.go_to_note)
            .in_place(Location::Step(loss.place())),
    }
}

impl App {
    pub(super) fn c64_export(&mut self) {
        let Some(target) = self.project.c64_target() else {
            self.browse(Purpose::C64Target);
            return;
        };
        let path = self.target_cart_path(&target.path);
        self.files
            .ask(FileRequest::ReadBytes { path }, Asked::C64Reading);
    }

    pub(super) fn finish_reading_c64_target(&mut self, path: PathBuf, current: &[u8]) {
        let last_written = self
            .project
            .c64_target()
            .and_then(|target| target.hash.clone());
        let Some(exported) = self.exported_goat_song() else {
            return;
        };
        let pending = PendingC64Export { path, exported };
        let question = match last_written {
            Some(hash) if hash == c64_target_hash(current) => {
                self.write_c64_target(pending);
                return;
            }
            Some(_) => CHANGED,
            None => EXISTS,
        };
        let text = format!("{} {question}", shown_name(&pending.path));
        self.ask(
            text,
            OVERWRITE,
            Accepted::OverwriteC64Target(Box::new(pending)),
        );
    }

    fn exported_goat_song(&mut self) -> Option<C64Exported> {
        match c64_export::export(&self.project, &self.goat_song_name()) {
            Ok(exported) => Some(exported),
            Err(C64ExportError::Refused(failures)) => {
                self.overlays.close_file_list();
                let hints = export_failure_hints(self.keyboard.keymap());
                self.report(refusal_report(&failures, &hints));
                None
            }
            Err(C64ExportError::TooBig(overflows)) => {
                self.overlays.close_file_list();
                let report = self.too_big_report(&overflows);
                self.report(report);
                None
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

    pub(super) fn write_c64_target(&mut self, pending: PendingC64Export) {
        self.write_c64_file(pending, Asked::C64Writing);
    }

    fn write_c64_file(&mut self, pending: PendingC64Export, asked: fn(FinishedC64Export) -> Asked) {
        let PendingC64Export { path, exported } = pending;
        let finished = FinishedC64Export {
            hash: c64_target_hash(&exported.goat_song_bytes),
            report: self.c64_export_report(&path, &exported),
        };
        self.files.ask(
            FileRequest::WriteBytes {
                path,
                contents: exported.goat_song_bytes,
            },
            asked(finished),
        );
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

    fn goat_song_name(&self) -> String {
        self.project_stem().unwrap_or_else(|| UNTITLED.to_owned())
    }

    pub(super) fn finish_writing_c64_target(&mut self, finished: FinishedC64Export) {
        if let Some(target) = self.project.c64_target() {
            let mut target = target.clone();
            target.hash = Some(finished.hash);
            self.project.set_c64_target(Some(target));
        }
        self.report(finished.report);
    }

    pub(super) fn make_new_c64_target(&mut self, path: PathBuf) {
        if let Some(exported) = self.exported_goat_song() {
            self.write_c64_file(PendingC64Export { path, exported }, Asked::MakingC64Target);
        }
    }

    pub(super) fn overwrite_picked_c64_target(&mut self, pending: PendingC64Export) {
        self.write_c64_file(pending, Asked::C64Adopting);
    }

    pub(super) fn finish_adopting_c64_target(&mut self, path: &Path, finished: FinishedC64Export) {
        self.overlays.close_file_list();
        self.project.set_c64_target(Some(C64Target {
            path: self.path_from_project(path),
            hash: Some(finished.hash),
        }));
        self.report(finished.report);
    }

    pub(super) fn pick_c64_target(&mut self, path: PathBuf) {
        self.files
            .ask(FileRequest::ReadBytes { path }, Asked::PickingC64Target);
    }

    pub(super) fn finish_picking_c64_target(&mut self, path: PathBuf, contents: &[u8]) {
        self.overlays.close_file_list();
        if !is_goattracker_song(contents) {
            self.report(Report::failure(cannot_use(&path, NOT_A_GOATTRACKER_SONG)));
            return;
        }
        let Some(exported) = self.exported_goat_song() else {
            return;
        };
        let text = format!("{} {EXISTS}", shown_name(&path));
        self.ask(
            text,
            OVERWRITE,
            Accepted::OverwritePickedC64Target(Box::new(PendingC64Export { path, exported })),
        );
    }
}
