use super::font::{GLYPH_HEIGHT, GLYPH_WIDTH, glyph};
use super::grid::{CELL_HEIGHT, CELL_WIDTH, Cell, Grid};
use super::palette::Colour;

pub const LOGICAL_WIDTH: u32 = 640;
pub const LOGICAL_HEIGHT: u32 = 360;

const SEPARATOR_COLUMN: usize = 2;
const SEPARATOR_ROW: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameSize {
    pub width: u32,
    pub height: u32,
}

impl FrameSize {
    pub const LANDSCAPE: Self = Self {
        width: LOGICAL_WIDTH,
        height: LOGICAL_HEIGHT,
    };
}

struct SeparatorLines {
    vertical: std::ops::Range<usize>,
    horizontal: std::ops::Range<usize>,
}

fn separator_lines(ch: char) -> Option<SeparatorLines> {
    let (vertical, horizontal) = match ch {
        '│' => (0..CELL_HEIGHT, 0..0),
        '─' => (0..0, 0..CELL_WIDTH),
        '├' => (0..CELL_HEIGHT, SEPARATOR_COLUMN..CELL_WIDTH),
        '┤' => (0..CELL_HEIGHT, 0..SEPARATOR_COLUMN + 1),
        '┴' => (0..SEPARATOR_ROW, 0..CELL_WIDTH),
        _ => return None,
    };
    Some(SeparatorLines {
        vertical,
        horizontal,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    width: usize,
    rgba: Vec<u8>,
}

impl Frame {
    pub fn from_grid(grid: &Grid) -> Self {
        Self::sized(grid, FrameSize::LANDSCAPE)
    }

    pub fn sized(grid: &Grid, size: FrameSize) -> Self {
        let width = size.width as usize;
        let mut frame = Self {
            width,
            rgba: Colour::Black.rgba().repeat(width * size.height as usize),
        };
        for row in 0..grid.rows() {
            for column in 0..grid.columns() {
                frame.draw_cell(
                    column * CELL_WIDTH,
                    row * CELL_HEIGHT,
                    grid.cell(column, row),
                );
            }
        }
        frame
    }

    pub fn rgba(&self) -> &[u8] {
        &self.rgba
    }

    fn draw_cell(&mut self, left: usize, top: usize, cell: Cell) {
        for y in 0..CELL_HEIGHT {
            for x in 0..CELL_WIDTH {
                self.set_pixel(left + x, top + y, cell.style.bg);
            }
        }
        if let Some(bar) = cell.bar {
            for y in 0..CELL_HEIGHT {
                for x in 0..usize::from(bar.pixels).min(CELL_WIDTH) {
                    self.set_pixel(left + x, top + y, bar.colour);
                }
            }
        }

        if let Some(lines) = separator_lines(cell.ch) {
            for y in lines.vertical {
                self.set_pixel(left + SEPARATOR_COLUMN, top + y, cell.style.fg);
            }
            for x in lines.horizontal {
                self.set_pixel(left + x, top + SEPARATOR_ROW, cell.style.fg);
            }
            return;
        }

        for (y, bits) in glyph(cell.ch).into_iter().enumerate().take(GLYPH_HEIGHT) {
            for x in 0..GLYPH_WIDTH {
                if bits & (1 << (GLYPH_WIDTH - 1 - x)) != 0 {
                    self.set_pixel(left + x, top + y, cell.style.fg);
                }
            }
        }
    }

    fn set_pixel(&mut self, x: usize, y: usize, colour: Colour) {
        let offset = (y * self.width + x) * 4;
        self.rgba[offset..offset + 4].copy_from_slice(&colour.rgba());
    }
}
