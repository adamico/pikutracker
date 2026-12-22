use super::App;
use super::exporting::{LOCATE, failure_item, failure_summary};
use super::file_conversations::Asked;
use super::files::{Accepted, FileRequest, OVERWRITE, cannot_use, shown_name};
use super::key_hints::{ExportFailureHints, LossHints, export_failure_hints, loss_hints};
use super::messages::{Location, LogItem, Report, Severity};
use super::panes::file_list::Purpose;
use crate::cart::SLOTS;
use crate::export::ExportFailure;
use crate::picotron_cart::PicotronCart;
use crate::picotron_export::{
    self, LossPlace, NotOwnedFile, PicotronExportError, PicotronExported, PicotronLoss, WrittenFor,
};
use crate::project::{OwnedFile, PhraseStep, PicotronTarget};
use crate::wording::{counted, counted_irregular};
use std::path::{Path, PathBuf};

const DELETE: &str = "DELETE";
const KEEP: &str = "KEEP";

#[derive(Debug)]
pub(super) struct PendingPicotronExport {
    pub(super) path: PathBuf,
    pub(super) exported: PicotronExported,
}

#[derive(Debug)]
pub(super) struct FinishedPicotronExport {
    owned_files: Vec<OwnedFile>,
    report: Report,
}

fn not_owned_report(files: &[NotOwnedFile], hints: &ExportFailureHints) -> Report {
    let items = files
        .iter()
        .map(|file| {
            let item = LogItem::new(Severity::Failure, file.to_string());
            match file.written_for {
                WrittenFor::Tune { first_row, .. } => {
                    item.with_hint(&hints.go_to_song)
                        .in_place(Location::SongCell {
                            song_row: first_row,
                            track: 0,
                        })
                }
                WrittenFor::LoosePhrases { first_phrase } => item
                    .with_hint(&hints.go_to_phrase)
                    .in_place(Location::PhraseStep(PhraseStep::first(first_phrase))),
            }
        })
        .collect();
    Report::failure(failure_summary(files.len())).with_items(items)
}

fn refusal_item(failure: ExportFailure, hints: &ExportFailureHints) -> LogItem {
    let too_big = |needed: usize, what: &str| {
        LogItem::new(
            Severity::Failure,
            format!("THE SONG NEEDS {needed} {what}, A CART HOLDS {SLOTS}"),
        )
    };
    match failure {
        ExportFailure::TooFewSfx { needed, .. } => too_big(needed, "SFX"),
        ExportFailure::TooFewPatterns { needed, .. } => too_big(needed, "PATTERNS"),
        _ => failure_item(failure, hints),
    }
}

pub(super) fn refusal_report(failures: &[ExportFailure], hints: &ExportFailureHints) -> Report {
    let items = failures
        .iter()
        .map(|&failure| refusal_item(failure, hints))
        .collect();
    Report::failure(failure_summary(failures.len())).with_items(items)
}

fn loss_item(loss: &PicotronLoss, hints: &LossHints) -> LogItem {
    let hint = match loss {
        PicotronLoss::CustomInstrument { .. } => &hints.go_to_note,
        PicotronLoss::Filters { .. } => &hints.go_to_phrase,
    };
    LogItem::new(Severity::Warning, loss.to_string())
        .with_hint(hint)
        .in_place(loss_location(loss.place()))
}

pub(super) const fn loss_location(place: LossPlace) -> Location {
    match place {
        LossPlace::Song(place) => Location::Step(place),
        LossPlace::LoosePhrase(step) => Location::PhraseStep(step),
    }
}

pub(super) fn counted_losses(count: usize) -> String {
    counted_irregular(count, "LOSS", "LOSSES")
}

impl App {
    pub(super) fn losses_report<Loss>(
        &self,
        text: String,
        losses: &[Loss],
        loss_item: fn(&Loss, &LossHints) -> LogItem,
    ) -> Report {
        if losses.is_empty() {
            return Report::info(text);
        }
        let hints = loss_hints(self.keyboard.keymap());
        let items = losses.iter().map(|loss| loss_item(loss, &hints)).collect();
        Report::warning(text).with_items(items)
    }
}

impl App {
    pub(super) fn picotron_export(&mut self) {
        let Some(target) = self.project.picotron_target() else {
            self.browse(Purpose::PicotronTarget);
            return;
        };
        let path = self.target_cart_path(&target.path);
        self.files
            .ask(FileRequest::ReadBytes { path }, Asked::PicotronReading);
    }

    pub(super) fn finish_reading_picotron_target(&mut self, path: PathBuf, original: &[u8]) {
        match picotron_export::export(&self.project, original) {
            Ok(exported) => {
                self.ask_about_changed_leftovers(PendingPicotronExport { path, exported });
            }
            Err(PicotronExportError::Refused(failures)) => {
                let hints = export_failure_hints(self.keyboard.keymap());
                self.report(refusal_report(&failures, &hints));
            }
            Err(PicotronExportError::NotOwned(files)) => {
                let hints = export_failure_hints(self.keyboard.keymap());
                self.report(not_owned_report(&files, &hints));
            }
            Err(PicotronExportError::UnreadableCart(error)) => {
                self.report(Report::failure(cannot_use(&path, &error.to_string())));
            }
        }
    }

    fn ask_about_changed_leftovers(&mut self, pending: PendingPicotronExport) {
        if pending.exported.changed_leftovers.is_empty() {
            self.ask_about_changed_files(pending);
            return;
        }
        let text = format!(
            "{} CHANGED IN {}, NO LONGER A TUNE",
            files_text(&pending.exported.changed_leftovers),
            shown_name(&pending.path),
        );
        self.ask_or_decline(
            text,
            DELETE,
            KEEP,
            Accepted::DeletePicotronLeftovers(Box::new(pending)),
        );
    }

    pub(super) fn ask_about_changed_files(&mut self, pending: PendingPicotronExport) {
        if pending.exported.changed_files.is_empty() {
            self.write_picotron_target(pending);
            return;
        }
        let text = format!(
            "{} CHANGED IN {}",
            files_text(&pending.exported.changed_files),
            shown_name(&pending.path),
        );
        self.ask(
            text,
            OVERWRITE,
            Accepted::OverwritePicotronFiles(Box::new(pending)),
        );
    }

    pub(super) fn keep_picotron_leftovers(&mut self, leftovers: &[String]) {
        if let Some(target) = self.project.picotron_target() {
            let mut target = target.clone();
            target
                .owned_files
                .retain(|file| !leftovers.contains(&file.path));
            self.project.set_picotron_target(Some(target));
        }
        self.picotron_export();
    }

    pub(super) fn write_picotron_target(&mut self, pending: PendingPicotronExport) {
        let PendingPicotronExport { path, exported } = pending;
        let written = format!(
            "EXPORTED TO {}: {}",
            shown_name(&path),
            counted(exported.files_written, "FILE"),
        );
        let text = if exported.losses.is_empty() {
            format!("{written}.")
        } else {
            format!("{written}, {}.", counted_losses(exported.losses.len()))
        };
        let report = self.losses_report(text, &exported.losses, loss_item);
        self.files.ask(
            FileRequest::WriteBytes {
                path,
                contents: exported.cart_bytes,
            },
            Asked::PicotronWriting(FinishedPicotronExport {
                owned_files: exported.owned_files,
                report,
            }),
        );
    }

    pub(super) fn finish_writing_picotron_target(&mut self, finished: FinishedPicotronExport) {
        if let Some(target) = self.project.picotron_target() {
            let mut target = target.clone();
            target.owned_files = finished.owned_files;
            self.project.set_picotron_target(Some(target));
        }
        self.report(finished.report);
    }

    pub(super) fn make_new_picotron_cart(&mut self, path: PathBuf) {
        let contents = PicotronCart::new_cart_bytes();
        self.files.ask(
            FileRequest::WriteBytes { path, contents },
            Asked::MakingPicotronCart,
        );
    }

    pub(super) fn finish_making_picotron_cart(&mut self, path: PathBuf) {
        self.adopt_picotron_target(&path);
        self.finish_reading_picotron_target(path, &PicotronCart::new_cart_bytes());
    }

    pub(super) fn pick_picotron_cart(&mut self, path: PathBuf) {
        self.files
            .ask(FileRequest::ReadBytes { path }, Asked::PickingPicotronCart);
    }

    pub(super) fn finish_picking_picotron_cart(&mut self, path: PathBuf, contents: &[u8]) {
        if let Err(error) = PicotronCart::read(contents) {
            self.overlays.close_file_list();
            self.report(Report::failure(cannot_use(&path, &error.to_string())));
            return;
        }
        self.adopt_picotron_target(&path);
        self.finish_reading_picotron_target(path, contents);
    }

    fn adopt_picotron_target(&mut self, path: &Path) {
        self.overlays.close_file_list();
        self.project.set_picotron_target(Some(PicotronTarget {
            path: self.path_from_project(path),
            owned_files: Vec::new(),
        }));
    }

    pub(super) fn ask_to_locate_picotron_cart(&mut self, path: &Path) {
        let text = format!("{} NOT FOUND", shown_name(path));
        self.ask(text, LOCATE, Accepted::LocatePicotronCart);
    }

    pub(super) fn locate_picotron_cart(&mut self, path: &Path) {
        self.overlays.close_file_list();
        let Some(mut target) = self.project.picotron_target().cloned() else {
            return;
        };
        target.path = self.path_from_project(path);
        self.project.set_picotron_target(Some(target));
        self.picotron_export();
    }
}

fn files_text(files: &[String]) -> String {
    files.join(", ").to_uppercase()
}
