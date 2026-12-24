use super::layout::{Layout, Orientation};
use super::messages::{Look, Notice};
use crate::screen::grid::{Grid, Style};
use crate::screen::palette::Colour;

const BAR: Style = Style {
    fg: Colour::LightGrey,
    bg: Colour::DarkBlue,
};
const INFO: Style = Style {
    fg: Colour::Black,
    bg: Colour::Green,
};
const FADING_INFO: Style = Style {
    fg: Colour::LightGrey,
    bg: Colour::DarkGreen,
};
const WARNING: Style = Style {
    fg: Colour::Black,
    bg: Colour::Orange,
};
const FAILURE: Style = Style {
    fg: Colour::White,
    bg: Colour::Red,
};
const QUESTION: Style = Style {
    fg: Colour::White,
    bg: Colour::Blue,
};

pub enum StatusLine<'a> {
    Question(String),
    Notice(&'a Notice),
    Remark(&'a str),
    Hints(String),
    Idle { project: &'a str, unsaved: bool },
}

pub fn draw(grid: &mut Grid, layout: &Layout, status: &StatusLine<'_>) {
    match status {
        StatusLine::Question(text) => draw_bar(grid, layout, text, QUESTION),
        StatusLine::Notice(notice) => draw_bar(grid, layout, notice.text(), notice_style(notice)),
        StatusLine::Remark(text) => draw_bar(grid, layout, text, BAR),
        StatusLine::Hints(text) => draw_bar(grid, layout, text, BAR),
        StatusLine::Idle { project, unsaved } => {
            draw_bar(grid, layout, "", BAR);
            let name = format!("{project}{}", if *unsaved { "*" } else { "" });
            let column = layout.columns.saturating_sub(name.chars().count());
            grid.put(column, layout.rows - 1, &name, BAR);
        }
    }
}

fn draw_bar(grid: &mut Grid, layout: &Layout, text: &str, style: Style) {
    let lines = match layout.orientation {
        Orientation::Landscape => vec![text.to_owned()],
        Orientation::Portrait => wrapped(text, layout.columns),
    };
    let first = layout.rows - lines.len();
    for (row, line) in (first..).zip(&lines) {
        grid.fill_row(row, style);
        grid.put(0, row, line, style);
    }
}

fn wrapped(text: &str, width: usize) -> Vec<String> {
    let mut rest: Vec<char> = text.chars().collect();
    let mut lines = Vec::new();
    while rest.len() > width {
        let end = rest[..=width]
            .iter()
            .rposition(|&ch| ch == ' ')
            .filter(|&end| end > 0)
            .unwrap_or(width);
        lines.push(rest.drain(..end).collect());
        let spaces = rest.iter().take_while(|&&ch| ch == ' ').count();
        rest.drain(..spaces);
    }
    lines.push(rest.into_iter().collect());
    lines
}

fn notice_style(notice: &Notice) -> Style {
    match notice.look() {
        Look::Info => INFO,
        Look::FadingInfo => FADING_INFO,
        Look::Warning => WARNING,
        Look::Failure => FAILURE,
    }
}
