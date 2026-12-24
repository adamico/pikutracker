use super::{HEADING, POINTER, VALUE, draw_title, stepped, tail};
use crate::app::Direction;
use crate::app::files::{DirectoryEntry, last_name};
use crate::app::importing::{ImportKind, PNG_CART_EXTENSION, TEXT_CART_EXTENSION, import_kind};
use crate::app::layout::Area;
use crate::c64_export::GOATTRACKER_SONG_EXTENSION;
use crate::nekomata_export::MAIN_FILE;
use crate::picotron_export::PICOTRON_CART_EXTENSION;
use crate::screen::grid::{Grid, Style};
use crate::screen::palette::Colour;
use std::path::{Component, Path, PathBuf};

pub const PROJECT_EXTENSION: &str = ".ptrk";
const PARENT: &str = "..";
const REFUSED_PICOTRON_EXTENSIONS: [&str; 2] = [".p64.png", ".p64.rom"];
const MAX_NAME: usize = 32;
const SLOT_WIDTH: usize = 22;
const NAME_LABEL: &str = "NAME ";
const RECENT_HEADING: &str = "RECENT";
const USE_THIS_FOLDER: &str = "USE THIS FOLDER";

const FOLDER: Style = Style::fg(Colour::Blue);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    Open,
    SaveAs,
    Import,
    TargetCart,
    LocateCart,
    PicotronTarget,
    LocatePicotronCart,
    C64Target,
    NekomataFolder,
    AudioFolder,
}

impl Purpose {
    pub fn takes_a_name(self) -> bool {
        matches!(
            self,
            Self::SaveAs | Self::TargetCart | Self::PicotronTarget | Self::C64Target
        )
    }

    const fn picks_a_folder(self) -> bool {
        matches!(self, Self::NekomataFolder | Self::AudioFolder)
    }

    fn lists(self, name: &str) -> bool {
        match self {
            Self::Open | Self::SaveAs => is_project_file(name),
            Self::Import => import_kind(name).is_some(),
            Self::TargetCart | Self::LocateCart => import_kind(name) == Some(ImportKind::Cart),
            Self::PicotronTarget | Self::LocatePicotronCart => is_picotron_cart(name),
            Self::C64Target => name.to_lowercase().ends_with(GOATTRACKER_SONG_EXTENSION),
            Self::NekomataFolder => name == MAIN_FILE,
            Self::AudioFolder => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Choice {
    Stay,
    Folder(PathBuf),
    Open(PathBuf),
    Import(PathBuf),
    TargetCart(PathBuf),
    LocatedCart(PathBuf),
    NewCart(PathBuf),
    RefusedPngNewCart,
    PicotronTarget(PathBuf),
    NewPicotronCart(PathBuf),
    LocatedPicotronCart(PathBuf),
    RefusedPicotronCart,
    C64Target(PathBuf),
    NewC64Target(PathBuf),
    NekomataFolder(PathBuf),
    AudioFolder(PathBuf),
    Save { path: PathBuf, exists: bool },
}

#[derive(Debug)]
struct Row {
    name: String,
    is_directory: bool,
}

#[derive(Debug)]
pub struct FileList {
    purpose: Purpose,
    directory: PathBuf,
    rows: Vec<Row>,
    recent_projects: Vec<PathBuf>,
    picked: usize,
    name: String,
    listed: bool,
}

impl FileList {
    pub fn new(purpose: Purpose, directory: PathBuf, name: String) -> Self {
        Self {
            purpose,
            directory,
            rows: vec![parent_row()],
            recent_projects: Vec::new(),
            picked: 0,
            name,
            listed: false,
        }
    }

    pub fn with_recent(mut self, recent: Vec<PathBuf>) -> Self {
        self.recent_projects = recent;
        self
    }

    pub fn purpose(&self) -> Purpose {
        self.purpose
    }

    pub fn show(&mut self, directory: PathBuf, entries: Vec<DirectoryEntry>) {
        let mut rows: Vec<Row> = entries
            .into_iter()
            .filter(|entry| entry.is_directory || self.purpose.lists(&entry.name))
            .map(|entry| Row {
                name: entry.name,
                is_directory: entry.is_directory,
            })
            .collect();
        rows.sort_by_key(|row| (!row.is_directory, row.name.to_lowercase()));
        rows.insert(0, parent_row());
        self.directory = directory;
        self.rows = rows;
        let newest_recent_project = 0;
        let first_folder_row = self.recent_projects.len();
        self.picked = if self.listed {
            first_folder_row
        } else {
            newest_recent_project
        };
        self.listed = true;
    }

    fn head_rows(&self) -> usize {
        usize::from(self.purpose.takes_a_name() || self.purpose.picks_a_folder())
    }

    fn top_rows(&self) -> usize {
        self.head_rows() + self.recent_projects.len()
    }

    pub fn move_cursor(&mut self, direction: Direction) {
        let (_, rows) = direction.column_and_row_delta();
        self.picked = stepped(self.picked, rows, self.rows.len() + self.top_rows());
    }

    pub fn type_char(&mut self, ch: char) {
        let allowed = ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.');
        if self.purpose.takes_a_name() && allowed && self.name.len() < MAX_NAME {
            self.name.push(ch);
            self.picked = 0;
        }
    }

    pub fn backspace(&mut self) {
        self.name.pop();
        self.picked = 0;
    }

    pub fn choose(&mut self) -> Choice {
        let Some(index) = self.picked.checked_sub(self.head_rows()) else {
            return match self.purpose {
                Purpose::TargetCart => self.new_cart_choice(),
                Purpose::PicotronTarget => self.new_picotron_cart_choice(),
                Purpose::C64Target => self.new_c64_target_choice(),
                Purpose::NekomataFolder => self.folder_choice(Choice::NekomataFolder),
                Purpose::AudioFolder => self.folder_choice(Choice::AudioFolder),
                _ => self.save_choice(),
            };
        };
        if let Some(recent) = self.recent_projects.get(index) {
            return Choice::Open(recent.clone());
        }
        let row = &self.rows[index - self.recent_projects.len()];
        if row.name == PARENT {
            Choice::Folder(parent_of(&self.directory))
        } else if row.is_directory {
            Choice::Folder(self.directory.join(&row.name))
        } else {
            match self.purpose {
                Purpose::Open => Choice::Open(self.directory.join(&row.name)),
                Purpose::Import => Choice::Import(self.directory.join(&row.name)),
                Purpose::TargetCart => Choice::TargetCart(self.directory.join(&row.name)),
                Purpose::LocateCart => Choice::LocatedCart(self.directory.join(&row.name)),
                Purpose::PicotronTarget => Choice::PicotronTarget(self.directory.join(&row.name)),
                Purpose::LocatePicotronCart => {
                    Choice::LocatedPicotronCart(self.directory.join(&row.name))
                }
                Purpose::C64Target => Choice::C64Target(self.directory.join(&row.name)),
                Purpose::NekomataFolder => self.folder_choice(Choice::NekomataFolder),
                Purpose::AudioFolder => self.folder_choice(Choice::AudioFolder),
                Purpose::SaveAs => {
                    self.name.clone_from(&row.name);
                    self.picked = 0;
                    Choice::Stay
                }
            }
        }
    }

    fn folder_choice(&self, picked: fn(PathBuf) -> Choice) -> Choice {
        if self.listed {
            picked(self.directory.clone())
        } else {
            Choice::Stay
        }
    }

    fn save_choice(&self) -> Choice {
        if self.name.is_empty() {
            return Choice::Stay;
        }
        let file_name = if is_project_file(&self.name) {
            self.name.clone()
        } else {
            format!("{}{PROJECT_EXTENSION}", self.name)
        };
        let exists = self.rows.iter().any(|row| row.name == file_name);
        Choice::Save {
            path: self.directory.join(file_name),
            exists,
        }
    }

    fn new_cart_choice(&self) -> Choice {
        if self.name.is_empty() || !self.listed {
            return Choice::Stay;
        }
        let lower = self.name.to_lowercase();
        if lower.ends_with(PNG_CART_EXTENSION) {
            return Choice::RefusedPngNewCart;
        }
        match self.existing_or_new(TEXT_CART_EXTENSION) {
            Ok(existing) => Choice::TargetCart(existing),
            Err(new) => Choice::NewCart(new),
        }
    }

    fn new_picotron_cart_choice(&self) -> Choice {
        if self.name.is_empty() || !self.listed {
            return Choice::Stay;
        }
        let lower = self.name.to_lowercase();
        if REFUSED_PICOTRON_EXTENSIONS
            .iter()
            .any(|extension| lower.ends_with(extension))
        {
            return Choice::RefusedPicotronCart;
        }
        match self.existing_or_new(PICOTRON_CART_EXTENSION) {
            Ok(existing) => Choice::PicotronTarget(existing),
            Err(new) => Choice::NewPicotronCart(new),
        }
    }

    fn new_c64_target_choice(&self) -> Choice {
        if self.name.is_empty() || !self.listed {
            return Choice::Stay;
        }
        match self.existing_or_new(GOATTRACKER_SONG_EXTENSION) {
            Ok(existing) => Choice::C64Target(existing),
            Err(new) => Choice::NewC64Target(new),
        }
    }

    fn existing_or_new(&self, extension: &str) -> Result<PathBuf, PathBuf> {
        let file_name = if self.name.to_lowercase().ends_with(extension) {
            self.name.clone()
        } else {
            format!("{}{extension}", self.name)
        };
        let existing = self
            .rows
            .iter()
            .find(|row| !row.is_directory && row.name.eq_ignore_ascii_case(&file_name));
        match existing {
            Some(row) => Ok(self.directory.join(&row.name)),
            None => Err(self.directory.join(file_name)),
        }
    }

    pub fn draw(&self, grid: &mut Grid, area: Area) {
        let title = match self.purpose {
            Purpose::Open => "OPEN PROJECT",
            Purpose::SaveAs => "SAVE PROJECT AS",
            Purpose::Import => "IMPORT FILE",
            Purpose::TargetCart => "TARGET CART",
            Purpose::LocateCart => "LOCATE CART",
            Purpose::PicotronTarget => "PICOTRON TARGET",
            Purpose::LocatePicotronCart => "LOCATE PICOTRON CART",
            Purpose::C64Target => "C64 TARGET",
            Purpose::NekomataFolder => "NEKOMATA FOLDER",
            Purpose::AudioFolder => "AUDIO EXPORT",
        };
        draw_title(grid, area.column, area.row, title, true);
        let mut row = area.row + 1;
        if !self.recent_projects.is_empty() {
            grid.put(area.column, row, RECENT_HEADING, HEADING);
            row += 1;
            for (index, path) in self.recent_projects.iter().enumerate() {
                self.draw_pointer(grid, area, row, self.head_rows() + index);
                grid.put(area.column + 1, row, &last_name(path), VALUE);
                row += 1;
            }
        }
        let directory = self.directory.to_string_lossy();
        grid.put(area.column, row, tail(&directory, SLOT_WIDTH + 1), HEADING);
        row += 1;

        if self.purpose.takes_a_name() {
            self.draw_pointer(grid, area, row, 0);
            let name = format!("{NAME_LABEL}{}_", self.name);
            grid.put(area.column + 1, row, tail(&name, SLOT_WIDTH), VALUE);
            row += 1;
        }

        if self.purpose.picks_a_folder() {
            self.draw_pointer(grid, area, row, 0);
            grid.put(area.column + 1, row, USE_THIS_FOLDER, VALUE);
            row += 1;
        }

        let visible = area.row + area.rows - row;
        let picked_row = self.picked.saturating_sub(self.top_rows());
        let first = (picked_row + 1).saturating_sub(visible);
        for (index, entry) in self.rows.iter().enumerate().skip(first).take(visible) {
            self.draw_pointer(grid, area, row, index + self.top_rows());
            let (text, style) = if entry.is_directory {
                (format!("{}/", entry.name), FOLDER)
            } else {
                (entry.name.clone(), VALUE)
            };
            grid.put(area.column + 1, row, &text, style);
            row += 1;
        }
    }

    fn draw_pointer(&self, grid: &mut Grid, area: Area, row: usize, index: usize) {
        if self.picked == index {
            grid.put(area.column, row, ">", POINTER);
        }
    }
}

fn parent_row() -> Row {
    Row {
        name: PARENT.to_owned(),
        is_directory: true,
    }
}

fn is_picotron_cart(name: &str) -> bool {
    name.to_lowercase().ends_with(PICOTRON_CART_EXTENSION)
}

fn is_project_file(name: &str) -> bool {
    name.to_lowercase().ends_with(PROJECT_EXTENSION)
}

fn parent_of(directory: &Path) -> PathBuf {
    match directory.components().next_back() {
        Some(Component::Normal(_)) => directory
            .parent()
            .map_or_else(|| PathBuf::from("."), Path::to_path_buf),
        _ => directory.join(PARENT),
    }
}
