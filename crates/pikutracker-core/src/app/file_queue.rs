use super::App;
use super::file_conversations::Asked;
use super::files::FileRequest;
use super::messages::Report;
use std::collections::VecDeque;

#[derive(Debug)]
pub(super) struct FileQueue {
    unwritten: VecDeque<FileRequest>,
    report: Report,
}

impl App {
    pub(super) fn write_files_then_report(
        &mut self,
        writes: impl IntoIterator<Item = FileRequest>,
        report: Report,
    ) {
        self.write_next_file(FileQueue {
            unwritten: writes.into_iter().collect(),
            report,
        });
    }

    pub(super) fn write_next_file(&mut self, mut queue: FileQueue) {
        match queue.unwritten.pop_front() {
            Some(write) => self.files.ask(write, Asked::QueueWriting(Box::new(queue))),
            None => self.report(queue.report),
        }
    }
}
