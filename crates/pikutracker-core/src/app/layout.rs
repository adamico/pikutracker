use crate::screen::frame::FrameSize;
use crate::screen::grid::{CELL_HEIGHT, CELL_WIDTH, GRID_COLUMNS, GRID_ROWS, Grid, Style};
use crate::screen::palette::Colour;
use crate::screen::viewport::{integer_scale, integer_scale_of};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    pub column: usize,
    pub row: usize,
    pub width: usize,
    pub rows: usize,
}

const STATUS_ROW: usize = GRID_ROWS - 1;

const PANE_ROWS: usize = STATUS_ROW;
const LEFT_SEPARATOR_COLUMN: usize = 30;
const RIGHT_SEPARATOR_COLUMN: usize = 50;
const MIDDLE_COLUMN: usize = LEFT_SEPARATOR_COLUMN + 1;
const MIDDLE_WIDTH: usize = RIGHT_SEPARATOR_COLUMN - MIDDLE_COLUMN;
const CHAIN_ROWS: usize = 18;
const MIDDLE_SEPARATOR_ROW: usize = CHAIN_ROWS;

pub const PHRASE: Area = Area {
    column: 0,
    row: 0,
    width: LEFT_SEPARATOR_COLUMN,
    rows: PANE_ROWS,
};
pub const CHAIN: Area = Area {
    column: MIDDLE_COLUMN,
    row: 0,
    width: MIDDLE_WIDTH,
    rows: CHAIN_ROWS,
};
pub const SONG: Area = Area {
    column: MIDDLE_COLUMN,
    row: MIDDLE_SEPARATOR_ROW + 1,
    width: MIDDLE_WIDTH,
    rows: PANE_ROWS - MIDDLE_SEPARATOR_ROW - 1,
};
pub const RIGHT_SLOT: Area = Area {
    column: RIGHT_SEPARATOR_COLUMN + 1,
    row: 0,
    width: GRID_COLUMNS - RIGHT_SEPARATOR_COLUMN - 1,
    rows: PANE_ROWS,
};

pub const LEFT_AREA: Area = Area {
    column: 0,
    row: 0,
    width: RIGHT_SEPARATOR_COLUMN,
    rows: PANE_ROWS,
};

const MIN_PORTRAIT_COLUMNS: usize = 60;
const MIN_PORTRAIT_ROWS: usize = 70;
const MIN_WIDE_PORTRAIT_COLUMNS: usize = 78;
const MIN_WIDE_PORTRAIT_ROWS: usize = 62;
const SMALLEST_PORTRAITS: [(usize, usize); 2] = [
    (MIN_PORTRAIT_COLUMNS, MIN_PORTRAIT_ROWS),
    (MIN_WIDE_PORTRAIT_COLUMNS, MIN_WIDE_PORTRAIT_ROWS),
];
const PORTRAIT_SEPARATOR_ROW: usize = 39;

const SEPARATOR: Style = Style::fg(Colour::DarkBlue);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Orientation {
    Landscape,
    Portrait,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HelpPlace {
    OverThePanes,
    RightSlot,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    pub orientation: Orientation,
    pub columns: usize,
    pub rows: usize,
    pub phrase: Area,
    pub chain: Area,
    pub song: Area,
    pub right_slot: Area,
    pub panes: Area,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowFit {
    pub layout: Layout,
    pub scale: u32,
}

impl WindowFit {
    pub fn of(window_width: u32, window_height: u32) -> Self {
        if window_height <= window_width {
            return Self {
                layout: Layout::LANDSCAPE,
                scale: integer_scale(window_width, window_height),
            };
        }
        let scale = SMALLEST_PORTRAITS
            .map(|(columns, rows)| {
                let smallest = Layout::portrait(columns, rows).frame_size();
                integer_scale_of(smallest, window_width, window_height)
            })
            .into_iter()
            .fold(1, u32::max);
        let cells = |pixels: u32, cell: usize| (pixels / scale) as usize / cell;
        Self {
            layout: Layout::portrait(
                cells(window_width, CELL_WIDTH),
                cells(window_height, CELL_HEIGHT),
            ),
            scale,
        }
    }
}

impl Layout {
    pub const LANDSCAPE: Self = Self {
        orientation: Orientation::Landscape,
        columns: GRID_COLUMNS,
        rows: GRID_ROWS,
        phrase: PHRASE,
        chain: CHAIN,
        song: SONG,
        right_slot: RIGHT_SLOT,
        panes: LEFT_AREA,
    };

    pub fn portrait(columns: usize, rows: usize) -> Self {
        let columns = columns.max(MIN_PORTRAIT_COLUMNS);
        let rows = rows.max(if columns < MIN_WIDE_PORTRAIT_COLUMNS {
            MIN_PORTRAIT_ROWS
        } else {
            MIN_WIDE_PORTRAIT_ROWS
        });
        let middle_width = columns - MIDDLE_COLUMN;
        let slot_row = PORTRAIT_SEPARATOR_ROW + 1;
        Self {
            orientation: Orientation::Portrait,
            columns,
            rows,
            phrase: Area {
                rows: PORTRAIT_SEPARATOR_ROW,
                ..PHRASE
            },
            chain: Area {
                width: middle_width,
                ..CHAIN
            },
            song: Area {
                width: middle_width,
                rows: PORTRAIT_SEPARATOR_ROW - SONG.row,
                ..SONG
            },
            right_slot: Area {
                column: 0,
                row: slot_row,
                width: columns,
                rows: rows - 1 - slot_row,
            },
            panes: Area {
                column: 0,
                row: 0,
                width: columns,
                rows: PORTRAIT_SEPARATOR_ROW,
            },
        }
    }

    pub fn frame_size(&self) -> FrameSize {
        match self.orientation {
            Orientation::Landscape => FrameSize::LANDSCAPE,
            Orientation::Portrait => FrameSize {
                width: (self.columns * CELL_WIDTH) as u32,
                height: (self.rows * CELL_HEIGHT) as u32,
            },
        }
    }

    pub(super) fn help_area(&self, place: HelpPlace) -> Area {
        match place {
            HelpPlace::OverThePanes => self.panes,
            HelpPlace::RightSlot => self.right_slot,
        }
    }

    pub(super) fn draw_the_slot_separator(&self, grid: &mut Grid) {
        match self.orientation {
            Orientation::Landscape => {
                for row in 0..PANE_ROWS {
                    grid.put(RIGHT_SEPARATOR_COLUMN, row, "│", SEPARATOR);
                }
            }
            Orientation::Portrait => {
                let line = "─".repeat(self.columns);
                grid.put(0, PORTRAIT_SEPARATOR_ROW, &line, SEPARATOR);
            }
        }
    }

    pub(super) fn draw_separators(&self, grid: &mut Grid) {
        self.draw_the_slot_separator(grid);
        for row in 0..self.panes.rows {
            grid.put(LEFT_SEPARATOR_COLUMN, row, "│", SEPARATOR);
        }
        let line = "─".repeat(self.chain.width);
        grid.put(MIDDLE_COLUMN, MIDDLE_SEPARATOR_ROW, &line, SEPARATOR);
        grid.put(LEFT_SEPARATOR_COLUMN, MIDDLE_SEPARATOR_ROW, "├", SEPARATOR);
        let (column, row, junction) = match self.orientation {
            Orientation::Landscape => (RIGHT_SEPARATOR_COLUMN, MIDDLE_SEPARATOR_ROW, "┤"),
            Orientation::Portrait => (LEFT_SEPARATOR_COLUMN, PORTRAIT_SEPARATOR_ROW, "┴"),
        };
        grid.put(column, row, junction, SEPARATOR);
    }
}
