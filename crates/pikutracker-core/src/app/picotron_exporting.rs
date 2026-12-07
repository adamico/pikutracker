use super::App;
use super::exporting::failure_report;
use super::file_conversations::Asked;
use super::files::{FileRequest, cannot_use, shown_name};
use super::key_hints::{PicotronLossHints, export_failure_hints, picotron_loss_hints};
use super::messages::{Location, LogItem, Report, Severity};
use super::panes::file_list::Purpose;
use crate::picotron_cart::PicotronCart;
use crate::picotron_export::{
    self, PICOTRON_CART_EXTENSION, PicotronExportError, PicotronExported, PicotronLoss,
};
use crate::project::PicotronTarget;
use crate::wording::{counted, counted_irregular};
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub(super) struct FinishedPicotronExport {
    report: Report,
}

fn loss_item(loss: &PicotronLoss, hints: &PicotronLossHints) -> LogItem {
    let hint = match loss {
        PicotronLoss::CustomInstrument { .. } => &hints.go_to_note,
        PicotronLoss::Filters { .. } => &hints.go_to_phrase,
    };
    LogItem::new(Severity::Warning, loss.to_string())
        .with_hint(hint)
        .in_place(Location::Step(loss.place()))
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
            Ok(exported) => self.write_picotron_target(path, exported),
            Err(PicotronExportError::Refused(failures)) => {
                let hints = export_failure_hints(self.keyboard.keymap());
                self.report(failure_report(&shown_name(&path), &failures, &hints));
            }
            Err(PicotronExportError::UnreadableCart(error)) => {
                self.report(Report::failure(cannot_use(&path, &error.to_string())));
            }
        }
    }

    fn write_picotron_target(&mut self, path: PathBuf, exported: PicotronExported) {
        let written = format!(
            "EXPORTED TO {}: {}",
            shown_name(&path),
            counted(exported.music_files.len(), "FILE"),
        );
        let report = if exported.losses.is_empty() {
            Report::info(format!("{written}."))
        } else {
            let hints = picotron_loss_hints(self.keyboard.keymap());
            let items = exported
                .losses
                .iter()
                .map(|loss| loss_item(loss, &hints))
                .collect();
            Report::warning(format!(
                "{written}, {}.",
                counted_irregular(exported.losses.len(), "LOSS", "LOSSES")
            ))
            .with_items(items)
        };
        self.files.ask(
            FileRequest::WriteBytes {
                path,
                contents: exported.cart_bytes,
            },
            Asked::PicotronWriting(FinishedPicotronExport { report }),
        );
    }

    pub(super) fn finish_writing_picotron_target(&mut self, finished: FinishedPicotronExport) {
        self.report(finished.report);
    }

    pub(super) fn new_picotron_cart_name(&self) -> String {
        self.project_path
            .as_deref()
            .and_then(Path::file_stem)
            .map_or_else(String::new, |stem| {
                format!("{}{PICOTRON_CART_EXTENSION}", stem.to_string_lossy())
            })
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
        }));
    }
}
