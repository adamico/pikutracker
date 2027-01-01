use super::App;
use super::exporting::refusal_report;
use super::file_queue::FileQueue;
use super::files::{FileRequest, shown_name};
use super::key_hints::export_failure_hints;
use super::messages::Report;
use super::panes::file_list::Purpose;
use crate::audio_export;
use crate::export::{self, ExportFailure};
use crate::wording::counted;
use std::path::PathBuf;

impl App {
    pub(super) fn audio_export(&mut self) {
        self.browse(Purpose::AudioFolder);
    }

    pub(super) fn audio_export_into(&mut self, folder: PathBuf) {
        self.overlays.close_file_list();
        let refused = export::notes_out_of_range(&self.project);
        if !refused.is_empty() {
            let hints = export_failure_hints(self.keyboard.keymap());
            self.report(refusal_report(&refused, &hints));
            return;
        }
        let files = audio_export::export(&self.project, &self.project_stem_or_untitled());
        if files.is_empty() {
            self.report(Report::info(ExportFailure::NothingToExport.to_string()));
            return;
        }
        let report = Report::info(format!(
            "EXPORTED {} TO {}",
            counted(files.len(), "AUDIO FILE"),
            shown_name(&folder)
        ));
        let writes = files.into_iter().map(|file| FileRequest::WriteBytes {
            path: folder.join(file.name),
            contents: file.contents,
        });
        self.write_next_file(FileQueue::new(writes, report));
    }
}
