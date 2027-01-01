use super::App;
use super::file_conversations::Asked;
use super::files::{FileRequest, shown_name};
use super::messages::Report;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub(super) struct FileQueue {
    unwritten: VecDeque<FileRequest>,
    report: Report,
    folder_shown_in_failures: Option<PathBuf>,
}

impl FileQueue {
    pub(super) fn new(writes: impl IntoIterator<Item = FileRequest>, report: Report) -> Self {
        Self {
            unwritten: writes.into_iter().collect(),
            report,
            folder_shown_in_failures: None,
        }
    }

    pub(super) fn showing_paths_in(self, folder: PathBuf) -> Self {
        Self {
            folder_shown_in_failures: Some(folder),
            ..self
        }
    }

    pub(super) fn failed_name(&self, path: &Path) -> String {
        match &self.folder_shown_in_failures {
            Some(folder) if path.starts_with(folder) => path.display().to_string(),
            _ => shown_name(path),
        }
    }
}

impl App {
    pub(super) fn write_next_file(&mut self, mut queue: FileQueue) {
        match queue.unwritten.pop_front() {
            Some(write) => self.files.ask(write, Asked::QueueWriting(Box::new(queue))),
            None => self.report(queue.report),
        }
    }
}
