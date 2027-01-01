#![allow(dead_code)]

pub mod instrument;
pub mod plain_data;
pub mod projects;
pub mod slices;
pub mod song;

use crate::support::pane_text;
use crate::support::wav::{self, Recording};
use instrument::{NekomataInstrument, read_instrument};
use pikutracker_core::app::{
    Action, App, Direction, DirectoryEntry, FileRequest, FileResponse, layout,
};
use pikutracker_core::project::Project;
use pikutracker_core::project_file;
use song::{NekomataSong, read_song, read_tune_list};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};

pub const PICO8_TICKS_PER_SECOND: f64 = 22_050.0 / 183.0;
pub const GAME: &str = "game";
pub const USE_THIS_FOLDER: &str = "USE THIS FOLDER";
const MAIN_LUA: &str = "main.lua";
const MAX_MOVES: usize = 64;

pub fn in_folder(path: &str) -> PathBuf {
    Path::new(".").join(path)
}

pub fn in_game(path: &str) -> PathBuf {
    in_folder(GAME).join(path)
}

#[derive(Debug, Default)]
pub struct Disk {
    files: BTreeMap<PathBuf, String>,
    bytes: BTreeMap<PathBuf, Vec<u8>>,
    failing: BTreeMap<PathBuf, String>,
    written: Vec<PathBuf>,
}

impl Disk {
    pub fn empty() -> Self {
        Self::default()
    }

    pub fn nekomata_project() -> Self {
        Self::empty().with(&in_game(MAIN_LUA), "")
    }

    pub fn with(mut self, path: &Path, contents: &str) -> Self {
        self.files.insert(path.to_path_buf(), contents.to_owned());
        self
    }

    pub fn failing_to_write(mut self, path: &Path, reason: &str) -> Self {
        self.failing.insert(path.to_path_buf(), reason.to_owned());
        self
    }

    pub fn written(&self) -> &[PathBuf] {
        &self.written
    }

    pub fn file(&self, path: &Path) -> Option<&str> {
        self.files.get(path).map(String::as_str)
    }

    pub fn written_bytes(&self, path: &Path) -> &[u8] {
        self.bytes.get(path).unwrap_or_else(|| {
            panic!(
                "{} not written; written: {:?}",
                path.display(),
                self.written
            )
        })
    }

    pub fn written_file(&self, path: &Path) -> &str {
        assert!(
            self.written.iter().any(|written| written == path),
            "{} not written; written: {:?}",
            path.display(),
            self.written
        );
        self.file(path).unwrap()
    }

    pub fn song(&self, path: &Path) -> NekomataSong {
        read_song(self.written_file(path))
            .unwrap_or_else(|problem| panic!("{}: {problem}", path.display()))
    }

    pub fn tune_list(&self, path: &Path) -> BTreeMap<String, usize> {
        read_tune_list(self.written_file(path))
            .unwrap_or_else(|problem| panic!("{}: {problem}", path.display()))
    }

    pub fn instrument(&self, path: &Path) -> NekomataInstrument {
        read_instrument(self.written_file(path))
            .unwrap_or_else(|problem| panic!("{}: {problem}", path.display()))
    }

    pub fn sample(&self, path: &Path) -> Recording {
        wav::read(self.written_bytes(path))
            .unwrap_or_else(|problem| panic!("{}: {problem}", path.display()))
    }

    pub fn written_in(&self, folder: &str) -> Vec<String> {
        let folder = in_game(folder);
        self.written
            .iter()
            .filter_map(|path| path.strip_prefix(&folder).ok())
            .map(|name| name.to_string_lossy().into_owned())
            .collect()
    }

    pub fn save_game_to(&self, folder: &Path) -> std::io::Result<()> {
        let game = in_folder(GAME);
        let texts = self
            .files
            .iter()
            .map(|(path, text)| (path, text.as_bytes()));
        let binaries = self
            .bytes
            .iter()
            .map(|(path, bytes)| (path, bytes.as_slice()));
        for (path, contents) in texts.chain(binaries) {
            let Ok(inside) = path.strip_prefix(&game) else {
                continue;
            };
            let saved = folder.join(inside);
            if let Some(parent) = saved.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(saved, contents)?;
        }
        Ok(())
    }

    pub fn serve(&mut self, app: &mut App) {
        loop {
            let requests = app.take_file_requests();
            if requests.is_empty() {
                return;
            }
            for request in requests {
                if let Some(response) = self.answer(request) {
                    app.receive_file(response);
                }
            }
        }
    }

    fn answer(&mut self, request: FileRequest) -> Option<FileResponse> {
        Some(match request {
            FileRequest::List { directory } => match self.entries(&directory) {
                Some(entries) => FileResponse::Listed { directory, entries },
                None => FileResponse::Missing { path: directory },
            },
            FileRequest::Read { path } => match self.files.get(&path) {
                Some(contents) => FileResponse::Read {
                    contents: contents.clone(),
                    path,
                },
                None => FileResponse::Missing { path },
            },
            FileRequest::Write { path, contents } => self.write(path, |disk, path| {
                disk.files.insert(path, contents);
            }),
            FileRequest::WriteBytes { path, contents } => self.write(path, |disk, path| {
                disk.bytes.insert(path, contents);
            }),
            FileRequest::ReadBytes { .. } | FileRequest::Rename { .. } => return None,
        })
    }

    fn write(&mut self, path: PathBuf, store: impl FnOnce(&mut Self, PathBuf)) -> FileResponse {
        if let Some(reason) = self.failing.get(&path) {
            return FileResponse::Failed {
                reason: reason.clone(),
                path,
            };
        }
        store(self, path.clone());
        self.written.push(path.clone());
        FileResponse::Written { path }
    }

    fn entries(&self, directory: &Path) -> Option<Vec<DirectoryEntry>> {
        let mut entries = BTreeSet::new();
        for path in self.files.keys().chain(self.bytes.keys()) {
            let Ok(inside) = path.strip_prefix(directory) else {
                continue;
            };
            let mut components = inside.components();
            let Some(Component::Normal(name)) = components.next() else {
                continue;
            };
            let is_directory = components.next().is_some();
            entries.insert((name.to_string_lossy().into_owned(), is_directory));
        }
        if entries.is_empty() && directory != Path::new(".") {
            return None;
        }
        Some(
            entries
                .into_iter()
                .map(|(name, is_directory)| DirectoryEntry { name, is_directory })
                .collect(),
        )
    }
}

pub fn right_slot_lines(app: &App) -> Vec<String> {
    (0..layout::RIGHT_SLOT.rows)
        .map(|row| pane_text(app, layout::RIGHT_SLOT, row))
        .collect()
}

pub fn move_to(app: &mut App, label: &str) {
    let picked = format!(">{label}");
    for _ in 0..MAX_MOVES {
        if right_slot_lines(app)
            .iter()
            .any(|line| line.starts_with(&picked))
        {
            return;
        }
        app.apply(Action::Move(Direction::Down));
    }
    panic!("no row {label} in {:#?}", right_slot_lines(app));
}

pub fn opened(project: &Project, file_name: &str, disk: &mut Disk) -> App {
    *disk = std::mem::take(disk).with(&in_folder(file_name), &project_file::write(project));
    let mut app = App::new();
    app.apply(Action::OpenProject);
    disk.serve(&mut app);
    move_to(&mut app, file_name);
    app.apply(Action::Confirm);
    disk.serve(&mut app);
    app
}

pub fn nekomata_export_into(app: &mut App, disk: &mut Disk, folder: &str) {
    app.apply(Action::NekomataExport);
    disk.serve(app);
    for name in Path::new(folder).components() {
        move_to(app, &format!("{}/", name.as_os_str().to_string_lossy()));
        app.apply(Action::Confirm);
        disk.serve(app);
    }
    move_to(app, USE_THIS_FOLDER);
    app.apply(Action::Confirm);
    disk.serve(app);
}

pub fn exported(project: &Project) -> Disk {
    let mut disk = Disk::nekomata_project();
    let mut app = opened(project, "song.ptrk", &mut disk);
    nekomata_export_into(&mut app, &mut disk, GAME);
    disk
}

const LOG_TITLE: &str = "LOG";
const OK: &str = "OK ";
const ERR: &str = "ERR ";
const WRN: &str = "WRN ";

pub fn log_items(app: &mut App) -> Vec<String> {
    if !right_slot_lines(app)[0].starts_with(LOG_TITLE) {
        app.apply(Action::ToggleLog);
    }
    let mut items: Vec<Option<String>> = Vec::new();
    for line in right_slot_lines(app).iter().skip(1) {
        let line = line.trim_start_matches('>').trim();
        if line.starts_with(OK) {
            items.push(None);
        } else if let Some(text) = [ERR, WRN]
            .iter()
            .find_map(|severity| line.strip_prefix(severity))
        {
            items.push(Some(text.trim().to_owned()));
        } else if let Some(Some(item)) = items.last_mut().filter(|_| !line.is_empty()) {
            item.push(' ');
            item.push_str(line);
        }
    }
    items.into_iter().flatten().collect()
}
