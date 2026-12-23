use super::App;
use super::file_conversations::Asked;
use super::files::{FileRequest, shown_name};
use super::messages::Report;
use super::panes::file_list::Purpose;
use crate::audio_export::{self, AudioFile};
use crate::wording::counted;
use std::path::PathBuf;

const NOTHING_TO_EXPORT: &str = "NOTHING TO EXPORT";

#[derive(Debug)]
pub(super) struct AudioWrites {
    folder: PathBuf,
    unwritten: Vec<AudioFile>,
    report: Report,
}

impl App {
    pub(super) fn audio_export(&mut self) {
        self.browse(Purpose::AudioFolder);
    }

    pub(super) fn audio_export_into(&mut self, folder: PathBuf) {
        self.overlays.close_file_list();
        let mut unwritten = audio_export::export(&self.project, &self.project_stem_or_untitled());
        if unwritten.is_empty() {
            self.report(Report::info(NOTHING_TO_EXPORT));
            return;
        }
        let report = Report::info(format!(
            "EXPORTED {} TO {}",
            counted(unwritten.len(), "AUDIO FILE"),
            shown_name(&folder)
        ));
        unwritten.reverse();
        self.write_next_audio_file(AudioWrites {
            folder,
            unwritten,
            report,
        });
    }

    pub(super) fn write_next_audio_file(&mut self, mut writes: AudioWrites) {
        let Some(file) = writes.unwritten.pop() else {
            self.report(writes.report);
            return;
        };
        self.files.ask(
            FileRequest::WriteBytes {
                path: writes.folder.join(&file.name),
                contents: file.contents,
            },
            Asked::AudioWriting(Box::new(writes)),
        );
    }
}
