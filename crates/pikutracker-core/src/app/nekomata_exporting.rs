use super::App;
use super::file_conversations::Asked;
use super::files::{DirectoryEntry, FileRequest, cannot_use, shown_name};
use super::key_hints::{LossHints, export_failure_hints, loss_hints};
use super::messages::{Location, LogItem, Report, Severity};
use super::panes::file_list::Purpose;
use super::picotron_exporting::{loss_location, refusal_report};
use crate::nekomata_export::{
    self, INSTRUMENTS_FOLDER, MAIN_FILE, NekomataExported, NekomataFile, NekomataLoss, file_prefix,
};
use crate::wording::counted_irregular;
use std::path::{Path, PathBuf};

const NOT_A_NEKOMATA_PROJECT: &str = "NOT A NEKOMATA PROJECT, IT HAS NO MAIN.LUA";

#[derive(Debug)]
pub(super) struct PendingNekomataExport {
    folder: PathBuf,
    exported: NekomataExported,
}

#[derive(Debug)]
pub(super) struct NekomataWrites {
    folder: PathBuf,
    unwritten: Vec<NekomataFile>,
    report: Report,
}

fn holds_a_file(entries: &[DirectoryEntry], name: &str) -> bool {
    entries
        .iter()
        .any(|entry| !entry.is_directory && entry.name == name)
}

fn loss_item(loss: &NekomataLoss, hints: &LossHints) -> LogItem {
    let (hint, location) = match loss {
        NekomataLoss::Filter { first_play, .. }
        | NekomataLoss::LeadInReplayed { first_play, .. } => {
            (&hints.go_to_phrase, loss_location(*first_play))
        }
        NekomataLoss::Arpeggio { first_play, .. }
        | NekomataLoss::ArpeggioOnRepeats { first_play, .. } => {
            (&hints.go_to_note, loss_location(*first_play))
        }
        NekomataLoss::CustomInstrument { instrument, .. } => {
            (&hints.go_to_instrument, Location::Instrument(*instrument))
        }
        NekomataLoss::TuneSuffixed { first_row, .. } => (
            &hints.go_to_song,
            Location::SongCell {
                song_row: *first_row,
                track: 0,
            },
        ),
    };
    LogItem::new(Severity::Warning, loss.to_string())
        .with_hint(hint)
        .in_place(location)
}

impl App {
    pub(super) fn nekomata_export(&mut self) {
        if self.exported_nekomata_files().is_none() {
            return;
        }
        match self.remembered_nekomata_folder() {
            Some(folder) => self.check_nekomata_folder(folder),
            None => self.browse(Purpose::NekomataFolder),
        }
    }

    pub(super) fn nekomata_export_to(&mut self) {
        if self.exported_nekomata_files().is_some() {
            self.browse(Purpose::NekomataFolder);
        }
    }

    fn exported_nekomata_files(&mut self) -> Option<NekomataExported> {
        let prefix = file_prefix(&self.project_stem_or_untitled());
        match nekomata_export::export(&self.project, &prefix) {
            Ok(exported) => Some(exported),
            Err(failures) => {
                self.overlays.close_file_list();
                let hints = export_failure_hints(self.keyboard.keymap());
                self.report(refusal_report(&failures, &hints));
                None
            }
        }
    }

    pub(super) fn check_nekomata_folder(&mut self, folder: PathBuf) {
        self.files.ask(
            FileRequest::List { directory: folder },
            Asked::NekomataChecking,
        );
    }

    pub(super) fn finish_checking_nekomata_folder(
        &mut self,
        folder: PathBuf,
        entries: &[DirectoryEntry],
    ) {
        self.overlays.close_file_list();
        if !holds_a_file(entries, MAIN_FILE) {
            self.report(Report::failure(cannot_use(&folder, NOT_A_NEKOMATA_PROJECT)));
            return;
        }
        self.remember_nekomata_folder(&folder);
        let Some(exported) = self.exported_nekomata_files() else {
            return;
        };
        let directory = folder.join(INSTRUMENTS_FOLDER);
        self.files.ask(
            FileRequest::List { directory },
            Asked::NekomataInstruments(Box::new(PendingNekomataExport { folder, exported })),
        );
    }

    pub(super) fn write_nekomata_files(
        &mut self,
        pending: PendingNekomataExport,
        existing_instruments: &[DirectoryEntry],
    ) {
        let PendingNekomataExport { folder, exported } = pending;
        let report = self.nekomata_export_report(&folder, &exported.losses);
        let missing_instruments = exported
            .instruments
            .into_iter()
            .filter(|file| !holds_a_file(existing_instruments, &file.file_name()));
        let mut unwritten: Vec<NekomataFile> = missing_instruments.chain(exported.songs).collect();
        unwritten.reverse();
        self.write_next_nekomata_file(NekomataWrites {
            folder,
            unwritten,
            report,
        });
    }

    fn nekomata_export_report(&self, folder: &Path, losses: &[NekomataLoss]) -> Report {
        let text = format!(
            "EXPORTED TO {}: {}.",
            shown_name(folder),
            counted_irregular(losses.len(), "LOSS", "LOSSES")
        );
        if losses.is_empty() {
            return Report::info(text);
        }
        let hints = loss_hints(self.keyboard.keymap());
        let items = losses.iter().map(|loss| loss_item(loss, &hints)).collect();
        Report::warning(text).with_items(items)
    }

    pub(super) fn write_next_nekomata_file(&mut self, mut writes: NekomataWrites) {
        let Some(file) = writes.unwritten.pop() else {
            self.report(writes.report);
            return;
        };
        let path = writes.folder.join(&file.path);
        self.files.ask(
            FileRequest::Write {
                path,
                contents: file.contents,
            },
            Asked::NekomataWriting(Box::new(writes)),
        );
    }
}
