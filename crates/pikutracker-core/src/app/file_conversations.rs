use super::audio_exporting::AudioWrites;
use super::c64_exporting::FinishedC64Export;
use super::exporting::FinishedPico8Export;
use super::files::{FileRequest, FileResponse};
use super::nekomata_exporting::{NekomataWrites, PendingNekomataExport};
use super::picotron_exporting::FinishedPicotronExport;
use crate::project::Project;
use std::path::PathBuf;

#[derive(Debug)]
pub(super) enum Asked {
    Listing,
    Opening,
    Importing,
    Saving(Box<Project>),
    Pico8Reading,
    Pico8Writing(FinishedPico8Export),
    CartViewReading,
    PickingCart,
    MakingCart,
    PicotronReading,
    PicotronWriting(FinishedPicotronExport),
    PickingPicotronCart,
    MakingPicotronCart,
    C64Reading,
    C64Writing(FinishedC64Export),
    C64Adopting(FinishedC64Export),
    PickingC64Target,
    MakingC64Target(FinishedC64Export),
    NekomataChecking,
    NekomataInstruments(Box<PendingNekomataExport>),
    NekomataWriting(Box<NekomataWrites>),
    AudioWriting(Box<AudioWrites>),
    SettingAsideState { state_file: PathBuf },
    SettingAsideConfig,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Success {
    Listed,
    Read,
    BytesRead,
    Written,
    Renamed,
}

#[derive(Debug)]
struct Conversation {
    success: Success,
    succeeded_at: PathBuf,
    failed_at: PathBuf,
    asked: Asked,
}

impl Conversation {
    fn answered_by(&self, response: &FileResponse) -> bool {
        let (success, path) = match response {
            FileResponse::Listed { directory, .. } => (Success::Listed, directory),
            FileResponse::Read { path, .. } => (Success::Read, path),
            FileResponse::BytesRead { path, .. } => (Success::BytesRead, path),
            FileResponse::Written { path } => (Success::Written, path),
            FileResponse::Renamed { path } => (Success::Renamed, path),
            FileResponse::Missing { path } | FileResponse::Failed { path, .. } => {
                return *path == self.failed_at;
            }
        };
        success == self.success && *path == self.succeeded_at
    }
}

#[derive(Debug, Default)]
pub(super) struct FileConversations {
    requests: Vec<FileRequest>,
    open: Vec<Conversation>,
}

impl FileConversations {
    pub(super) fn ask(&mut self, request: FileRequest, asked: Asked) {
        let (success, succeeded_at, failed_at) = match &request {
            FileRequest::List { directory } => (Success::Listed, directory, directory),
            FileRequest::Read { path } => (Success::Read, path, path),
            FileRequest::ReadBytes { path } => (Success::BytesRead, path, path),
            FileRequest::Write { path, .. } | FileRequest::WriteBytes { path, .. } => {
                (Success::Written, path, path)
            }
            FileRequest::Rename { from, to } => (Success::Renamed, to, from),
        };
        self.open.push(Conversation {
            success,
            succeeded_at: succeeded_at.clone(),
            failed_at: failed_at.clone(),
            asked,
        });
        self.requests.push(request);
    }

    pub(super) fn send_without_waiting(&mut self, request: FileRequest) {
        self.requests.push(request);
    }

    pub(super) fn take_requests(&mut self) -> Vec<FileRequest> {
        std::mem::take(&mut self.requests)
    }

    pub(super) fn waiting(&self) -> bool {
        !self.open.is_empty()
    }

    pub(super) fn answer(&mut self, response: &FileResponse) -> Option<Asked> {
        let index = self
            .open
            .iter()
            .position(|conversation| conversation.answered_by(response))?;
        Some(self.open.remove(index).asked)
    }
}
