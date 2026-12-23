use super::c64_exporting::PendingC64Export;
use super::file_conversations::Asked;
use super::importing::TEXT_CART_EXTENSION;
use super::messages::Report;
use super::overlays::Overlay;
use super::panes::file_list::{Choice, FileList, Purpose};
use super::paths::{relative_path, resolved};
use super::picotron_exporting::PendingPicotronExport;
use super::{Action, App, Focus};
use crate::c64_export::GOATTRACKER_SONG_EXTENSION;
use crate::export::Exported;
use crate::picotron_export::PICOTRON_CART_EXTENSION;
use crate::project::{C64Target, PicotronTarget, Project, TargetCart};
use crate::project_file;
use std::borrow::Cow;
use std::path::{Path, PathBuf};

pub(super) const UNTITLED: &str = "Untitled";
const ONLY_P8_NEW_CARTS: &str = "A NEW CART MUST BE A .P8 FILE, NOT .P8.PNG";
const NOT_FOUND: &str = "not found";
pub(super) const OVERWRITE: &str = "OVERWRITE";
pub(super) const EXISTS: &str = "EXISTS";
const UNSAVED_QUESTION: &str = "UNSAVED CHANGES WILL BE LOST";
const DISCARD: &str = "DISCARD";
const CANCEL: &str = "CANCEL";
const ONLY_TEXT_PICOTRON_CARTS: &str =
    "A PICOTRON CART MUST BE A .P64 FILE, NOT .P64.PNG OR .P64.ROM";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileRequest {
    List { directory: PathBuf },
    Read { path: PathBuf },
    ReadBytes { path: PathBuf },
    Write { path: PathBuf, contents: String },
    WriteBytes { path: PathBuf, contents: Vec<u8> },
    Rename { from: PathBuf, to: PathBuf },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DirectoryEntry {
    pub name: String,
    pub is_directory: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileResponse {
    Listed {
        directory: PathBuf,
        entries: Vec<DirectoryEntry>,
    },
    Read {
        path: PathBuf,
        contents: String,
    },
    BytesRead {
        path: PathBuf,
        contents: Vec<u8>,
    },
    Written {
        path: PathBuf,
    },
    Renamed {
        path: PathBuf,
    },
    Missing {
        path: PathBuf,
    },
    Failed {
        path: PathBuf,
        reason: String,
    },
}

#[derive(Debug)]
pub(super) enum Accepted {
    NewProject,
    BrowseToOpen,
    BrowseToImport,
    Quit,
    SaveOver(PathBuf),
    PurgeUnused,
    OverwriteCart(PathBuf, Box<Exported>),
    LocateCart,
    DeletePicotronLeftovers(Box<PendingPicotronExport>),
    OverwritePicotronFiles(Box<PendingPicotronExport>),
    LocatePicotronCart,
    OverwriteC64Target(Box<PendingC64Export>),
    OverwritePickedC64Target(Box<PendingC64Export>),
}

#[derive(Debug)]
pub(super) struct Question {
    pub(super) text: String,
    pub(super) answer: &'static str,
    pub(super) declined: &'static str,
    accepted: Accepted,
}

impl Question {
    pub(super) fn purge_unused(text: String, answer: &'static str) -> Self {
        Self {
            text,
            answer,
            declined: CANCEL,
            accepted: Accepted::PurgeUnused,
        }
    }
}

pub(super) fn cannot_use(path: &Path, reason: &str) -> String {
    format!("CANNOT USE {}: {reason}", shown_name(path))
}

pub(super) fn last_name(path: &Path) -> Cow<'_, str> {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
}

pub(super) fn shown_name(path: &Path) -> String {
    last_name(path).to_uppercase()
}

trait LinkedFile: Clone {
    fn path_mut(&mut self) -> &mut String;
}

impl LinkedFile for TargetCart {
    fn path_mut(&mut self) -> &mut String {
        &mut self.path
    }
}

impl LinkedFile for PicotronTarget {
    fn path_mut(&mut self) -> &mut String {
        &mut self.path
    }
}

impl LinkedFile for C64Target {
    fn path_mut(&mut self) -> &mut String {
        &mut self.path
    }
}

fn moved<T: LinkedFile>(
    linked: Option<&T>,
    new_path: impl FnOnce(&str) -> Option<String>,
) -> Option<T> {
    let mut linked = linked?.clone();
    *linked.path_mut() = new_path(linked.path_mut())?;
    Some(linked)
}

pub(super) fn folder_of(path: &Path) -> PathBuf {
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.to_path_buf(),
        _ => PathBuf::from("."),
    }
}

impl App {
    pub fn has_unsaved_changes(&self) -> bool {
        self.project != self.saved_project
    }

    pub fn take_file_requests(&mut self) -> Vec<FileRequest> {
        self.files.take_requests()
    }

    pub fn receive_file(&mut self, response: FileResponse) {
        if let Some(asked) = self.files.answer(&response) {
            self.hear_back(response, asked);
        }
        self.announce_help_when_free();
    }

    fn hear_back(&mut self, response: FileResponse, asked: Asked) {
        match (response, asked) {
            (FileResponse::Listed { directory, entries }, Asked::Listing) => {
                if let Some(list) = self.overlays.file_list() {
                    list.show(directory, entries);
                }
            }
            (FileResponse::Listed { directory, entries }, Asked::NekomataChecking) => {
                self.finish_checking_nekomata_folder(directory, &entries);
            }
            (FileResponse::Listed { entries, .. }, Asked::NekomataInstruments(pending)) => {
                self.write_nekomata_files(*pending, &entries);
            }
            (FileResponse::Missing { .. }, Asked::NekomataInstruments(pending)) => {
                self.write_nekomata_files(*pending, &[]);
            }
            (FileResponse::Read { path, contents }, Asked::Opening) => {
                self.finish_opening(path, &contents);
            }
            (FileResponse::BytesRead { path, contents }, asked) => match asked {
                Asked::Importing => self.finish_importing(path, &contents),
                Asked::Pico8Reading => self.finish_reading_target(path, &contents),
                Asked::CartViewReading => self.show_cart_in_view(&contents),
                Asked::PickingCart => self.finish_picking_cart(&path, &contents),
                Asked::PicotronReading => self.finish_reading_picotron_target(path, &contents),
                Asked::PickingPicotronCart => self.finish_picking_picotron_cart(path, &contents),
                Asked::PickingC64Target => self.finish_picking_c64_target(path, &contents),
                Asked::C64Reading => self.finish_reading_c64_target(path, &contents),
                _ => {}
            },
            (FileResponse::Written { path }, asked) => match asked {
                Asked::Saving(project) => self.finish_saving(path, *project),
                Asked::Pico8Writing(finished) => self.finish_writing_target(finished),
                Asked::MakingCart => self.finish_making_cart(&path),
                Asked::PicotronWriting(finished) => self.finish_writing_picotron_target(finished),
                Asked::MakingPicotronCart => self.finish_making_picotron_cart(path),
                Asked::C64Writing(finished) => self.finish_writing_c64_target(finished),
                Asked::MakingC64Target(finished) | Asked::C64Adopting(finished) => {
                    self.finish_adopting_c64_target(&path, finished);
                }
                Asked::AudioWriting(writes) => self.write_next_audio_file(*writes),
                Asked::NekomataWriting(writes) => self.write_next_nekomata_file(*writes),
                _ => {}
            },
            (FileResponse::Renamed { .. }, Asked::SettingAsideState { state_file }) => {
                self.state_file = Some(state_file);
            }
            (FileResponse::Missing { path }, Asked::Pico8Reading) => self.ask_to_locate(&path),
            (FileResponse::Missing { path }, Asked::PicotronReading) => {
                self.ask_to_locate_picotron_cart(&path);
            }
            (FileResponse::Missing { path }, asked) => self.file_failed(&path, NOT_FOUND, asked),
            (FileResponse::Failed { path, reason }, asked) => {
                self.file_failed(&path, &reason, asked);
            }
            _ => {}
        }
    }

    fn finish_opening(&mut self, path: PathBuf, contents: &str) {
        self.overlays.close_file_list();
        let name = shown_name(&path);
        match project_file::parse(contents) {
            Ok(project) => {
                self.directory = folder_of(&path);
                self.replace_project(project, Some(path.clone()));
                self.report(Report::info(format!("OPENED {name}")));
                self.remember_project(path);
            }
            Err(error) => self.report(Report::failure(format!(
                "CANNOT OPEN {name}: {}",
                error.to_string().to_uppercase()
            ))),
        }
    }

    fn finish_saving(&mut self, path: PathBuf, project: Project) {
        self.adopt_saved_cart_path(&project);
        self.saved_project = project;
        self.directory = folder_of(&path);
        self.report(Report::info(format!("SAVED {}", shown_name(&path))));
        self.project_path = Some(path.clone());
        self.remember_project(path);
    }

    fn file_failed(&mut self, path: &Path, reason: &str, asked: Asked) {
        let reason = reason.to_uppercase();
        let name = shown_name(path);
        let summary = match asked {
            Asked::Listing => format!("CANNOT LIST {}: {reason}", path.display()),
            Asked::Opening => {
                self.overlays.close_file_list();
                format!("CANNOT OPEN {name}: {reason}")
            }
            Asked::Importing => {
                self.overlays.close_file_list();
                format!("CANNOT IMPORT {name}: {reason}")
            }
            Asked::Saving(_) => format!("CANNOT SAVE {name}: {reason}"),
            Asked::Pico8Reading
            | Asked::Pico8Writing(_)
            | Asked::PicotronReading
            | Asked::PicotronWriting(_)
            | Asked::C64Reading
            | Asked::C64Writing(_)
            | Asked::C64Adopting(_)
            | Asked::NekomataInstruments(_)
            | Asked::NekomataWriting(_)
            | Asked::AudioWriting(_) => {
                format!("CANNOT EXPORT TO {name}: {reason}")
            }
            Asked::NekomataChecking => {
                self.overlays.close_file_list();
                cannot_use(path, &reason)
            }
            Asked::CartViewReading => {
                self.show_unreadable_cart_in_view(reason);
                return;
            }
            Asked::PickingCart | Asked::PickingPicotronCart | Asked::PickingC64Target => {
                cannot_use(path, &reason)
            }
            Asked::MakingCart | Asked::MakingPicotronCart | Asked::MakingC64Target(_) => {
                format!("CANNOT CREATE {name}: {reason}")
            }
            Asked::SettingAsideState { .. } => format!(
                "CANNOT RENAME {name} TO {name}.BAD: {reason}. RECENT PROJECTS ARE NOT SAVED THIS SESSION"
            ),
            Asked::SettingAsideConfig => format!("CANNOT RENAME {name} TO {name}.BAD: {reason}"),
        };
        self.report(Report::failure(summary));
    }

    pub(super) fn ask(&mut self, text: String, answer: &'static str, accepted: Accepted) {
        self.ask_or_decline(text, answer, CANCEL, accepted);
    }

    pub(super) fn ask_or_decline(
        &mut self,
        text: String,
        answer: &'static str,
        declined: &'static str,
        accepted: Accepted,
    ) {
        self.overlays.open(Overlay::Question(Question {
            text,
            answer,
            declined,
            accepted,
        }));
    }

    pub(super) fn replace_project(&mut self, project: Project, path: Option<PathBuf>) {
        self.transport.reset();
        self.saved_project = project.clone();
        self.project = project;
        self.history.clear();
        self.overlays.reset_for_new_project();
        self.selection_start = None;
        self.clipboard = None;
        self.project_path = path;
        self.song = Default::default();
        self.chain = Default::default();
        self.phrase.return_to_top();
        self.multitrack = Default::default();
        self.shown = Default::default();
        self.show_what_the_cursors_point_at();
        self.focus = Focus::Song;
        self.played_pane = Focus::Song;
    }

    pub(super) fn new_project(&mut self) {
        if self.has_unsaved_changes() {
            self.ask_about_unsaved_changes(Accepted::NewProject);
        } else {
            self.replace_project(Project::new(), None);
        }
    }

    pub(super) fn open_project(&mut self) {
        if self.has_unsaved_changes() {
            self.ask_about_unsaved_changes(Accepted::BrowseToOpen);
        } else {
            self.browse(Purpose::Open);
        }
    }

    pub(super) fn import(&mut self) {
        if self.has_unsaved_changes() {
            self.ask_about_unsaved_changes(Accepted::BrowseToImport);
        } else {
            self.browse(Purpose::Import);
        }
    }

    pub(super) fn quit(&mut self) {
        if self.has_unsaved_changes() {
            self.ask_about_unsaved_changes(Accepted::Quit);
        } else {
            self.quitting = true;
        }
    }

    pub fn wants_to_quit(&self) -> bool {
        self.quitting
    }

    fn ask_about_unsaved_changes(&mut self, accepted: Accepted) {
        self.ask(UNSAVED_QUESTION.to_owned(), DISCARD, accepted);
    }

    pub(super) fn save(&mut self) {
        match self.project_path.clone() {
            Some(path) => self.write_project(path),
            None => self.save_as(),
        }
    }

    pub(super) fn save_as(&mut self) {
        self.browse(Purpose::SaveAs);
    }

    pub(super) fn browse(&mut self, purpose: Purpose) {
        let name = match purpose {
            Purpose::TargetCart => self.new_file_name(TEXT_CART_EXTENSION),
            Purpose::PicotronTarget => self.new_file_name(PICOTRON_CART_EXTENSION),
            Purpose::C64Target => self.new_file_name(GOATTRACKER_SONG_EXTENSION),
            _ => self
                .project_path
                .as_deref()
                .and_then(Path::file_name)
                .map_or_else(String::new, |name| name.to_string_lossy().into_owned()),
        };
        let directory = match purpose {
            Purpose::TargetCart
            | Purpose::LocateCart
            | Purpose::PicotronTarget
            | Purpose::LocatePicotronCart
            | Purpose::C64Target
            | Purpose::NekomataFolder
            | Purpose::AudioFolder => self.target_cart_folder().to_path_buf(),
            Purpose::Open | Purpose::SaveAs | Purpose::Import => self.directory.clone(),
        };
        let recent = match purpose {
            Purpose::Open => self
                .app_state
                .recent_projects()
                .iter()
                .filter(|recent| Some(recent.as_path()) != self.project_path.as_deref())
                .cloned()
                .collect(),
            Purpose::SaveAs
            | Purpose::Import
            | Purpose::TargetCart
            | Purpose::LocateCart
            | Purpose::PicotronTarget
            | Purpose::LocatePicotronCart
            | Purpose::C64Target
            | Purpose::NekomataFolder
            | Purpose::AudioFolder => Vec::new(),
        };
        let list = FileList::new(purpose, directory.clone(), name).with_recent(recent);
        self.overlays.open(Overlay::FileList(list));
        self.list_folder(directory);
    }

    fn list_folder(&mut self, directory: PathBuf) {
        self.files
            .ask(FileRequest::List { directory }, Asked::Listing);
    }

    fn project_saved_in(&self, folder: &Path) -> Project {
        let mut project = self.project.clone();
        if resolved(self.target_cart_folder()) == resolved(folder) {
            return project;
        }
        let rebased = |path: &str| {
            relative_path(folder, &self.target_cart_path(path))
                .map(|path| path.to_string_lossy().into_owned())
        };
        if let Some(target) = moved(self.project.target_cart(), rebased) {
            project.set_target_cart(Some(target));
        }
        if let Some(target) = moved(self.project.picotron_target(), rebased) {
            project.set_picotron_target(Some(target));
        }
        if let Some(target) = moved(self.project.c64_target(), rebased) {
            project.set_c64_target(Some(target));
        }
        project
    }

    fn adopt_saved_cart_path(&mut self, saved: &Project) {
        let saved_cart = saved.target_cart().map(|target| target.path.clone());
        if let Some(target) = moved(self.project.target_cart(), |_| saved_cart) {
            self.project.set_target_cart(Some(target));
        }
        let saved_picotron = saved.picotron_target().map(|target| target.path.clone());
        if let Some(target) = moved(self.project.picotron_target(), |_| saved_picotron) {
            self.project.set_picotron_target(Some(target));
        }
        let saved_c64 = saved.c64_target().map(|target| target.path.clone());
        if let Some(target) = moved(self.project.c64_target(), |_| saved_c64) {
            self.project.set_c64_target(Some(target));
        }
    }

    fn write_project(&mut self, path: PathBuf) {
        self.overlays.close_file_list();
        let project = self.project_saved_in(&folder_of(&path));
        let contents = project_file::write(&project);
        self.files.ask(
            FileRequest::Write { path, contents },
            Asked::Saving(Box::new(project)),
        );
    }

    pub(super) fn answer_question(&mut self, action: Action) {
        match action {
            Action::Cancel => {
                let leftovers = match self.overlays.top() {
                    Some(Overlay::Question(Question {
                        accepted: Accepted::DeletePicotronLeftovers(pending),
                        ..
                    })) => Some(pending.exported.changed_leftovers.clone()),
                    _ => None,
                };
                self.overlays.close_question();
                if let Some(leftovers) = leftovers {
                    self.keep_picotron_leftovers(&leftovers);
                }
            }
            Action::Confirm => {
                if let Some(question) = self.overlays.take_question() {
                    match question.accepted {
                        Accepted::NewProject => self.replace_project(Project::new(), None),
                        Accepted::BrowseToOpen => self.browse(Purpose::Open),
                        Accepted::BrowseToImport => self.browse(Purpose::Import),
                        Accepted::Quit => self.quitting = true,
                        Accepted::SaveOver(path) => self.write_project(path),
                        Accepted::PurgeUnused => self.purge_unused(),
                        Accepted::OverwriteCart(path, exported) => {
                            self.write_target(path, *exported);
                        }
                        Accepted::LocateCart => self.browse(Purpose::LocateCart),
                        Accepted::DeletePicotronLeftovers(pending) => {
                            self.ask_about_changed_files(*pending);
                        }
                        Accepted::OverwritePicotronFiles(pending) => {
                            self.write_picotron_target(*pending);
                        }
                        Accepted::LocatePicotronCart => self.browse(Purpose::LocatePicotronCart),
                        Accepted::OverwriteC64Target(pending) => self.write_c64_target(*pending),
                        Accepted::OverwritePickedC64Target(pending) => {
                            self.overwrite_picked_c64_target(*pending);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    pub(super) fn use_file_list(&mut self, action: Action) {
        let Some(list) = self.overlays.file_list() else {
            return;
        };
        match action {
            Action::Move(direction) => list.move_cursor(direction),
            Action::TypeChar(ch) => list.type_char(ch),
            Action::Backspace => list.backspace(),
            Action::Cancel => {
                self.overlays.close_file_list();
            }
            Action::Confirm => {
                let choice = list.choose();
                self.follow_choice(choice);
            }
            _ => {}
        }
    }

    fn follow_choice(&mut self, choice: Choice) {
        match choice {
            Choice::Stay => {}
            Choice::Folder(directory) => self.list_folder(directory),
            Choice::Open(path) => self.files.ask(FileRequest::Read { path }, Asked::Opening),
            Choice::Import(path) => self
                .files
                .ask(FileRequest::ReadBytes { path }, Asked::Importing),
            Choice::TargetCart(path) => self
                .files
                .ask(FileRequest::ReadBytes { path }, Asked::PickingCart),
            Choice::LocatedCart(path) => self.locate_target_cart(&path),
            Choice::NewCart(path) => self.make_new_cart(path),
            Choice::RefusedPngNewCart => self.remark = Some(ONLY_P8_NEW_CARTS.into()),
            Choice::PicotronTarget(path) => self.pick_picotron_cart(path),
            Choice::NewPicotronCart(path) => self.make_new_picotron_cart(path),
            Choice::LocatedPicotronCart(path) => self.locate_picotron_cart(&path),
            Choice::RefusedPicotronCart => self.remark = Some(ONLY_TEXT_PICOTRON_CARTS.into()),
            Choice::C64Target(path) => self.pick_c64_target(path),
            Choice::NewC64Target(path) => self.make_new_c64_target(path),
            Choice::NekomataFolder(folder) => self.check_nekomata_folder(folder),
            Choice::AudioFolder(folder) => self.audio_export_into(folder),
            Choice::Save { path, exists: true } => {
                let text = format!("{} {EXISTS}", shown_name(&path));
                self.ask(text, OVERWRITE, Accepted::SaveOver(path));
            }
            Choice::Save {
                path,
                exists: false,
            } => self.write_project(path),
        }
    }

    pub(super) fn project_stem(&self) -> Option<String> {
        self.project_path
            .as_deref()
            .and_then(Path::file_stem)
            .map(|stem| stem.to_string_lossy().into_owned())
    }

    pub(super) fn project_stem_or_untitled(&self) -> String {
        self.project_stem().unwrap_or_else(|| UNTITLED.to_owned())
    }

    fn new_file_name(&self, extension: &str) -> String {
        self.project_stem()
            .map_or_else(String::new, |stem| format!("{stem}{extension}"))
    }

    pub(super) fn project_name(&self) -> String {
        self.project_path
            .as_deref()
            .map_or_else(|| UNTITLED.to_uppercase(), shown_name)
    }

    pub fn window_title(&self) -> String {
        let name = self
            .project_path
            .as_deref()
            .and_then(Path::file_name)
            .map_or_else(
                || UNTITLED.to_owned(),
                |name| name.to_string_lossy().into_owned(),
            );
        let star = if self.has_unsaved_changes() { "*" } else { "" };
        format!("{name}{star} - pikutracker")
    }
}
