use super::{DIMMED, HEADING, POINTER, VALUE, draw_title, stepped, tail};
use crate::app::layout::Area;
use crate::app::{Action, Direction, KeyContext};
use crate::keymap::{Keymap, Trigger};
use crate::screen::grid::Grid;

const EXPORTS: [Action; 6] = [
    Action::Pico8Export,
    Action::PicotronExport,
    Action::C64Export,
    Action::AudioExport,
    Action::NekomataExport,
    Action::NekomataExportTo,
];
const FIRST_ROW: usize = 1;
const GAP: usize = 2;

#[derive(Debug)]
pub struct ExportMenu {
    picked: usize,
}

impl ExportMenu {
    pub fn starting_on(export: Option<Action>) -> Self {
        let picked = EXPORTS
            .into_iter()
            .position(|listed| Some(listed) == export)
            .unwrap_or(0);
        Self { picked }
    }

    pub fn lists(action: Action) -> bool {
        EXPORTS.contains(&action)
    }

    pub fn move_cursor(&mut self, direction: Direction) {
        let (_, rows) = direction.column_and_row_delta();
        self.picked = stepped(self.picked, rows, EXPORTS.len());
    }

    pub fn picked(&self) -> Action {
        EXPORTS[self.picked]
    }

    pub fn draw(
        &self,
        grid: &mut Grid,
        area: Area,
        keymap: &Keymap,
        target_name: impl Fn(Action) -> Option<String>,
    ) {
        draw_title(
            grid,
            area.column,
            area.row,
            &Action::ExportMenu.name(),
            true,
        );
        let keys = EXPORTS.map(|export| bound_key(keymap, export));
        let key_column = area.column + 1 + widest(&EXPORTS.map(Action::name)) + GAP;
        let target_column = match widest(&keys) {
            0 => key_column,
            width => key_column + width + GAP,
        };
        let target_width = (area.column + area.width).saturating_sub(target_column);
        for (index, (export, key)) in EXPORTS.into_iter().zip(&keys).enumerate() {
            let row = area.row + FIRST_ROW + index;
            if index == self.picked {
                grid.put(area.column, row, ">", POINTER);
            }
            grid.put(area.column + 1, row, &export.name(), VALUE);
            grid.put(key_column, row, key, HEADING);
            if let Some(name) = target_name(export) {
                grid.put(target_column, row, tail(&name, target_width), DIMMED);
            }
        }
    }
}

fn bound_key(keymap: &Keymap, export: Action) -> String {
    keymap
        .triggers_for(export, KeyContext::Navigation)
        .first()
        .map(Trigger::to_string)
        .unwrap_or_default()
}

fn widest(texts: &[impl AsRef<str>]) -> usize {
    texts
        .iter()
        .map(|text| text.as_ref().chars().count())
        .max()
        .unwrap_or(0)
}
