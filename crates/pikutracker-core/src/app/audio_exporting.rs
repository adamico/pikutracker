use super::App;
use super::files::{FileRequest, shown_name};
use super::messages::Report;
use super::panes::file_list::Purpose;
use crate::audio_export;
use crate::export::ExportFailure;
use crate::wording::counted;
use std::path::PathBuf;

impl App {
    pub(super) fn audio_export(&mut self) {
        self.browse(Purpose::AudioFolder);
    }

    pub(super) fn audio_export_into(&mut self, folder: PathBuf) {
        self.overlays.close_file_list();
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
        self.write_files_then_report(writes, report);
    }
}
