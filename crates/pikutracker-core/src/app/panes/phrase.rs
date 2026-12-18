use super::title_number::TitleNumber;
use super::{
    DIMMED, EFFECT_NAMES, EMPTY, HEADING, LOOP_MARK, PEN_LABEL, SELECTED, VALUE,
    draw_out_of_range_flag, draw_row_label, draw_styled_value, stepped,
};
use crate::app::layout::Area;
use crate::app::selection::{CellPosition, CellRange};
use crate::app::{Direction, KeyContext};
use crate::pen::{Pen, PenField};
use crate::project::{
    FIRST_CUSTOM_INSTRUMENT, LAST_CUSTOM_INSTRUMENT, MAX_STEPS, NOTE_NAMES, Phrase, PhraseId,
    SEMITONES_PER_OCTAVE, Step,
};
use crate::screen::grid::Grid;
use crate::synth::{FX_ARP_FAST, FX_ARP_SLOW, FX_SLIDE};
use std::ops::RangeInclusive;

const TITLE_NAME: &str = "PHRASE";
const FIRST_HEADER_ROW: usize = 1;
const FIRST_PEN_ROW: usize = FIRST_HEADER_ROW + HEADER_LABELS.len();
const STEP_HEADING_ROW: usize = FIRST_HEADER_ROW + HEADER_CELLS.len();
const FIRST_STEP_ROW: usize = STEP_HEADING_ROW + 1;
const OUT_OF_RANGE_COLUMN: usize = 20;
const BPM_COLUMN: usize = 20;
const PEN_NAME_COLUMN: usize = 13;

const COARSE_SPEED: i32 = 16;
const COARSE_LOOP: i32 = 4;
const LOOP_MARK_COLUMN: usize = 2;
const SILENT_STEPS_TEXT_COLUMN: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum StepCell {
    Pitch,
    Instrument,
    Volume,
    Effect,
}

pub(super) const STEP_CELLS: [(StepCell, usize, &str); 4] = [
    (StepCell::Pitch, 3, "..."),
    (StepCell::Instrument, 8, "."),
    (StepCell::Volume, 13, "."),
    (StepCell::Effect, 17, "."),
];

pub(super) const STEP_HEADING: &str = "   NOTE INST VOL FX";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HeaderCell {
    Speed,
    LoopStart,
    LoopEnd,
    Noiz,
    Buzz,
    Detune,
    Reverb,
    Dampen,
    Pen(PenField),
}

const HEADER_CELLS: [&[(HeaderCell, usize)]; 4] = [
    &[
        (HeaderCell::Speed, 4),
        (HeaderCell::LoopStart, 13),
        (HeaderCell::LoopEnd, 16),
    ],
    &[
        (HeaderCell::Noiz, 3),
        (HeaderCell::Buzz, 9),
        (HeaderCell::Detune, 15),
        (HeaderCell::Reverb, 21),
        (HeaderCell::Dampen, 27),
    ],
    &[
        (HeaderCell::Pen(PenField::Octave), 4),
        (HeaderCell::Pen(PenField::Instrument), 11),
    ],
    &[
        (HeaderCell::Pen(PenField::Volume), 4),
        (HeaderCell::Pen(PenField::Effect), 11),
    ],
];

const HEADER_LABELS: [&[(&str, usize)]; 2] = [
    &[("SPD", 0), ("LOOP", 8)],
    &[("NZ", 0), ("BZ", 6), ("DT", 12), ("RV", 18), ("DP", 24)],
];

const PEN_LABELS: [&[(&str, usize)]; 2] = [&[("OCT", 0), ("INS", 7)], &[("VOL", 0), ("FX", 7)]];

#[derive(Clone, Copy, Debug)]
pub struct PhraseView<'a> {
    pub id: Option<PhraseId>,
    pub phrase: &'a Phrase,
    pub transpose: i8,
    pub playing_step: Option<usize>,
    pub pen_instrument_name: Option<&'a str>,
}

#[derive(Debug, Default)]
pub struct PhrasePane {
    step: usize,
    column: usize,
    header_row: Option<usize>,
    title: TitleNumber,
    pen: Pen,
    first_digit: Option<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PhraseCursorPlace {
    step: usize,
    column: usize,
    header_row: Option<usize>,
    on_title: bool,
}

impl PhrasePane {
    pub fn cursor_place(&self) -> PhraseCursorPlace {
        PhraseCursorPlace {
            step: self.step,
            column: self.column,
            header_row: self.header_row,
            on_title: self.title.has_cursor(),
        }
    }

    pub fn return_to(&mut self, place: PhraseCursorPlace) {
        self.step = place.step;
        self.column = place.column;
        self.header_row = place.header_row;
        self.title.set_cursor(place.on_title);
    }

    pub fn on_title(&self) -> bool {
        self.title.has_cursor()
    }

    pub fn step(&self) -> usize {
        self.step
    }

    pub fn note_step(&self) -> Option<usize> {
        matches!(
            self.step_cell(),
            Some(StepCell::Pitch | StepCell::Instrument)
        )
        .then_some(self.step)
    }

    pub fn jump_to(&mut self, step: usize) {
        self.step = step.min(MAX_STEPS - 1);
        self.header_row = None;
        self.title.set_cursor(false);
    }

    pub fn return_to_top(&mut self) {
        self.step = 0;
        self.column = 0;
        self.header_row = None;
        self.title.set_cursor(false);
    }

    pub fn key_context(&self) -> KeyContext {
        if self.step_cell() == Some(StepCell::Pitch) {
            KeyContext::PhrasePitch
        } else {
            KeyContext::PhraseValue
        }
    }

    pub fn move_cursor(&mut self, direction: Direction) {
        let (columns, rows) = direction.column_and_row_delta();
        if self.title.has_cursor() {
            self.title.set_cursor(rows <= 0);
            return;
        }
        match self.header_row {
            Some(row) => self.move_in_header(row, columns, rows),
            None if rows < 0 && self.step == 0 => self.enter_header(),
            None => {
                self.column = stepped(self.column, columns, STEP_CELLS.len());
                self.step = stepped(self.step, rows, MAX_STEPS);
            }
        }
    }

    fn move_in_header(&mut self, row: usize, columns: isize, rows: isize) {
        if rows < 0 && row == 0 {
            self.title.set_cursor(true);
            return;
        }
        if rows > 0 && row + 1 == HEADER_CELLS.len() {
            self.header_row = None;
            return;
        }
        let row = stepped(row, rows, HEADER_CELLS.len());
        self.header_row = Some(row);
        self.column = stepped(self.column, columns, HEADER_CELLS[row].len());
    }

    fn enter_header(&mut self) {
        let row = HEADER_CELLS.len() - 1;
        self.header_row = Some(row);
        self.column = self.column.min(HEADER_CELLS[row].len() - 1);
    }

    fn step_cell(&self) -> Option<StepCell> {
        if self.on_title() {
            return None;
        }
        match self.header_row {
            Some(_) => None,
            None => Some(STEP_CELLS[self.column].0),
        }
    }

    fn header_cell(&self) -> Option<HeaderCell> {
        let row = self.header_row.filter(|_| !self.on_title())?;
        Some(HEADER_CELLS[row][self.column].0)
    }

    pub fn enter_note(&mut self, phrase: &mut Phrase, piano_key: u8) {
        if self.step_cell() != Some(StepCell::Pitch) {
            return;
        }
        self.pen.write_note(phrase.step_mut(self.step), piano_key);
        self.step = stepped(self.step, 1, MAX_STEPS);
    }

    pub fn instrument_under_cursor(&self, phrase: &Phrase) -> Option<u8> {
        (self.step_cell() == Some(StepCell::Instrument)).then(|| {
            let step = phrase.step(self.step);
            if step.is_silent() {
                self.pen.instrument()
            } else {
                step.instrument()
            }
        })
    }

    pub fn is_on_the_last_instrument(&self, phrase: &Phrase) -> bool {
        self.edited_instrument(phrase) == Some(LAST_CUSTOM_INSTRUMENT)
    }

    pub fn edited_instrument(&self, phrase: &Phrase) -> Option<u8> {
        if self.pen_field() == Some(PenField::Instrument) {
            return Some(self.pen.instrument());
        }
        (self.step_cell() == Some(StepCell::Instrument))
            .then(|| phrase.step(self.step).instrument())
    }

    pub fn pen(&self) -> Pen {
        self.pen
    }

    pub fn set_pen(&mut self, pen: Pen) {
        self.pen = pen;
    }

    pub fn nudge_octave(&mut self, up: bool) {
        self.pen.nudge(PenField::Octave, up);
    }

    pub fn is_on_the_pen(&self) -> bool {
        self.pen_field().is_some()
    }

    fn pen_field(&self) -> Option<PenField> {
        match self.header_cell()? {
            HeaderCell::Pen(field) => Some(field),
            _ => None,
        }
    }

    pub fn type_pen_digit(&mut self, digit: u8) {
        if let Some(field) = self.pen_field() {
            self.pen.set(field, digit);
        }
    }

    pub fn nudge_pen(&mut self, up: bool) {
        if let Some(field) = self.pen_field() {
            self.pen.nudge(field, up);
        }
    }

    pub fn finish_typing(&mut self) {
        self.first_digit = None;
        self.title.finish_typing();
    }

    pub fn title_mut(&mut self) -> &mut TitleNumber {
        &mut self.title
    }

    pub fn type_digit(&mut self, phrase: &mut Phrase, digit: u8) {
        let typed = self.first_digit.map_or(0, |high| high << 4) | digit;
        let two_digits = matches!(
            self.header_cell(),
            Some(HeaderCell::Speed | HeaderCell::LoopStart | HeaderCell::LoopEnd)
        );
        self.first_digit = two_digits.then_some(digit);
        let value = i32::from(if two_digits { typed } else { digit });
        self.set_cell(phrase, value);
    }

    pub fn nudge(&mut self, phrase: &mut Phrase, up: bool, coarse: bool) {
        let amount = if coarse { self.coarse_amount() } else { 1 };
        let delta = if up { amount } else { -amount };
        let value = self.cell_value(phrase) + delta;
        self.set_cell(phrase, value);
    }

    fn coarse_amount(&self) -> i32 {
        match (self.step_cell(), self.header_cell()) {
            (Some(StepCell::Pitch), _) => SEMITONES_PER_OCTAVE,
            (_, Some(HeaderCell::Speed)) => COARSE_SPEED,
            (_, Some(HeaderCell::LoopStart | HeaderCell::LoopEnd)) => COARSE_LOOP,
            _ => 1,
        }
    }

    fn cell_value(&self, phrase: &Phrase) -> i32 {
        let step = phrase.step(self.step);
        let filters = phrase.filters();
        match (self.step_cell(), self.header_cell()) {
            (Some(StepCell::Pitch), _) => i32::from(step.pitch()),
            (Some(StepCell::Instrument), _) => i32::from(step.instrument()),
            (Some(StepCell::Volume), _) => i32::from(step.volume()),
            (Some(StepCell::Effect), _) => i32::from(step.effect()),
            (_, Some(HeaderCell::Speed)) => i32::from(phrase.speed()),
            (_, Some(HeaderCell::LoopStart)) => i32::from(phrase.loop_start()),
            (_, Some(HeaderCell::LoopEnd)) => i32::from(phrase.loop_end()),
            (_, Some(HeaderCell::Noiz)) => i32::from(filters.noiz()),
            (_, Some(HeaderCell::Buzz)) => i32::from(filters.buzz()),
            (_, Some(HeaderCell::Detune)) => i32::from(filters.detune()),
            (_, Some(HeaderCell::Reverb)) => i32::from(filters.reverb()),
            (_, Some(HeaderCell::Dampen)) => i32::from(filters.dampen()),
            (_, Some(HeaderCell::Pen(_))) | (None, None) => 0,
        }
    }

    fn set_cell(&mut self, phrase: &mut Phrase, value: i32) {
        if let Some(cell) = self.step_cell() {
            self.set_step_cell(phrase, cell, value);
        }
        match self.header_cell() {
            Some(HeaderCell::Speed) => phrase.set_speed(value),
            Some(HeaderCell::LoopStart) => phrase.set_loop_start(value),
            Some(HeaderCell::LoopEnd) => phrase.set_loop_end(value),
            Some(HeaderCell::Noiz) => phrase.filters_mut().set_noiz(value > 0),
            Some(HeaderCell::Buzz) => phrase.filters_mut().set_buzz(value > 0),
            Some(HeaderCell::Detune) => phrase.filters_mut().set_detune(value),
            Some(HeaderCell::Reverb) => phrase.filters_mut().set_reverb(value),
            Some(HeaderCell::Dampen) => phrase.filters_mut().set_dampen(value),
            Some(HeaderCell::Pen(_)) | None => {}
        }
    }

    fn set_step_cell(&mut self, phrase: &mut Phrase, cell: StepCell, value: i32) {
        let step = phrase.step_mut(self.step);
        match cell {
            StepCell::Pitch => step.set_pitch(value),
            StepCell::Instrument => {
                step.set_instrument(value);
                self.pen.set(PenField::Instrument, step.instrument());
            }
            StepCell::Volume => {
                step.set_volume(value);
                self.pen.set(PenField::Volume, step.volume());
            }
            StepCell::Effect => {
                step.set_effect(value);
                self.pen.set(PenField::Effect, step.effect());
            }
        }
    }

    pub fn cell(&self) -> Option<CellPosition> {
        self.step_cell().is_some().then_some(CellPosition {
            column: self.column,
            row: self.step,
        })
    }

    pub fn nudge_cells(&self, phrase: &mut Phrase, cells: CellRange, up: bool, coarse: bool) {
        for index in cells.rows() {
            let step = phrase.step_mut(index);
            if !step.is_silent() {
                for column in cells.columns() {
                    nudge_step_cell(step, STEP_CELLS[column].0, up, coarse);
                }
            }
        }
    }

    pub fn clear_cells(&self, phrase: &mut Phrase, cells: CellRange) {
        for index in cells.rows() {
            let step = phrase.step_mut(index);
            for column in cells.columns() {
                match STEP_CELLS[column].0 {
                    StepCell::Pitch => *step = Step::default(),
                    StepCell::Effect => step.set_effect(0),
                    StepCell::Instrument | StepCell::Volume => step.set_volume(0),
                }
            }
        }
    }

    pub fn copy(&self, phrase: &Phrase, cells: CellRange) -> Vec<Step> {
        cells.rows().map(|index| phrase.step(index)).collect()
    }

    pub fn paste(
        &self,
        phrase: &mut Phrase,
        columns: &RangeInclusive<usize>,
        rows: &[Step],
    ) -> usize {
        let fitting = rows.len().min(MAX_STEPS.saturating_sub(self.step));
        for (index, source) in (self.step..).zip(&rows[..fitting]) {
            let step = phrase.step_mut(index);
            *step = pasted_step(*step, *source, columns);
        }
        rows.len() - fitting
    }

    pub fn draw_selection(&self, grid: &mut Grid, area: Area, cells: CellRange) {
        for index in cells.rows() {
            for column in cells.columns() {
                if (index, column) != (self.step, self.column) {
                    let (_, offset, empty) = STEP_CELLS[column];
                    let row = area.row + FIRST_STEP_ROW + index;
                    grid.restyle(area.column + offset, row, empty.len(), SELECTED);
                }
            }
        }
    }

    pub fn follow(&mut self, step: usize) {
        let step = step.min(MAX_STEPS - 1);
        if self.step != step {
            self.step = step;
            self.finish_typing();
        }
    }

    pub fn draw(&self, grid: &mut Grid, area: Area, focused: bool, view: PhraseView) {
        let PhraseView {
            id,
            phrase,
            transpose,
            playing_step,
            pen_instrument_name,
        } = view;
        let number = id.map(PhraseId::number);
        self.title.draw(grid, area, TITLE_NAME, number, focused);
        self.draw_header(grid, area, focused, phrase);
        self.draw_pen_names(grid, area, pen_instrument_name);
        grid.put(
            area.column,
            area.row + STEP_HEADING_ROW,
            STEP_HEADING,
            HEADING,
        );
        let loop_start = phrase.phrase_loop().map(|steps| steps.start);
        let steps: [Step; MAX_STEPS] = std::array::from_fn(|index| phrase.step(index));

        for index in 0..MAX_STEPS {
            let row = area.row + FIRST_STEP_ROW + index;
            let label = format!("{index:02X}");
            let plays = index < phrase.length();
            if plays {
                draw_row_label(grid, area.column, row, &label, playing_step == Some(index));
            } else {
                grid.put(area.column, row, &label, DIMMED);
            }
            if loop_start == Some(index) {
                grid.put(area.column + LOOP_MARK_COLUMN, row, "<", LOOP_MARK);
            }
            let on_this_step = focused && self.step_cell().is_some() && index == self.step;
            let texts = step_texts(phrase.step(index), ghost(&steps, index));
            for (cell, ((_, offset, _), text)) in STEP_CELLS.iter().zip(&texts).enumerate() {
                let is_cursor = on_this_step && cell == self.column;
                let style = if !plays {
                    DIMMED
                } else if phrase.step(index).is_silent() {
                    EMPTY
                } else {
                    VALUE
                };
                draw_styled_value(grid, area.column + offset, row, text, is_cursor, style);
            }
            if phrase.step_is_out_of_range(index, transpose) {
                draw_out_of_range_flag(grid, area.column + OUT_OF_RANGE_COLUMN, row);
            }
        }
        draw_silent_steps(grid, area, phrase, playing_step);
    }

    fn draw_header(&self, grid: &mut Grid, area: Area, focused: bool, phrase: &Phrase) {
        let filters = phrase.filters();
        for (row, labels) in HEADER_LABELS.iter().enumerate() {
            for (label, offset) in *labels {
                let screen_row = area.row + FIRST_HEADER_ROW + row;
                grid.put(area.column + offset, screen_row, label, HEADING);
            }
        }
        for (row, labels) in PEN_LABELS.iter().enumerate() {
            for (label, offset) in *labels {
                let screen_row = area.row + FIRST_PEN_ROW + row;
                grid.put(area.column + offset, screen_row, label, PEN_LABEL);
            }
        }
        let bpm = format!("BPM {}", phrase.bpm());
        let bpm_row = area.row + FIRST_HEADER_ROW;
        grid.put(area.column + BPM_COLUMN, bpm_row, &bpm, HEADING);

        for (row, cells) in HEADER_CELLS.iter().enumerate() {
            for (column, (cell, offset)) in cells.iter().enumerate() {
                let text = match cell {
                    HeaderCell::Speed => format!("{:02X}", phrase.speed()),
                    HeaderCell::LoopStart => format!("{:02X}", phrase.loop_start()),
                    HeaderCell::LoopEnd => format!("{:02X}", phrase.loop_end()),
                    HeaderCell::Noiz => u8::from(filters.noiz()).to_string(),
                    HeaderCell::Buzz => u8::from(filters.buzz()).to_string(),
                    HeaderCell::Detune => filters.detune().to_string(),
                    HeaderCell::Reverb => filters.reverb().to_string(),
                    HeaderCell::Dampen => filters.dampen().to_string(),
                    HeaderCell::Pen(field) => format!("{:X}", self.pen.value(*field)),
                };
                let is_cursor = focused
                    && self.header_cell().is_some()
                    && self.header_row == Some(row)
                    && self.column == column;
                let screen_row = area.row + FIRST_HEADER_ROW + row;
                draw_styled_value(
                    grid,
                    area.column + offset,
                    screen_row,
                    &text,
                    is_cursor,
                    VALUE,
                );
            }
        }
    }

    fn draw_pen_names(&self, grid: &mut Grid, area: Area, instrument_name: Option<&str>) {
        let column = area.column + PEN_NAME_COLUMN;
        if let Some(name) = instrument_name {
            grid.put(column, area.row + FIRST_PEN_ROW, name, PEN_LABEL);
        }
        let effect = EFFECT_NAMES[usize::from(self.pen.effect())];
        grid.put(column, area.row + FIRST_PEN_ROW + 1, effect, PEN_LABEL);
    }
}

fn draw_silent_steps(grid: &mut Grid, area: Area, phrase: &Phrase, playing_step: Option<usize>) {
    let Some(count) = phrase
        .length()
        .checked_sub(MAX_STEPS)
        .filter(|&count| count > 0)
    else {
        return;
    };
    let row = area.row + FIRST_STEP_ROW + MAX_STEPS;
    let playing = playing_step.is_some_and(|step| step >= MAX_STEPS);
    draw_row_label(grid, area.column, row, &format!("+{count:02X}"), playing);
    let loop_start = phrase
        .phrase_loop()
        .map(|steps| steps.start)
        .filter(|&start| start >= MAX_STEPS);
    let text = match loop_start {
        Some(start) => format!(" SILENT  LOOP {start:02X}"),
        None => " SILENT".to_string(),
    };
    grid.put(area.column + SILENT_STEPS_TEXT_COLUMN, row, &text, DIMMED);
}

fn nudge_step_cell(step: &mut Step, cell: StepCell, up: bool, coarse: bool) {
    let amount = if coarse && cell == StepCell::Pitch {
        SEMITONES_PER_OCTAVE
    } else {
        1
    };
    let delta = if up { amount } else { -amount };
    match cell {
        StepCell::Pitch => step.set_pitch(i32::from(step.pitch()) + delta),
        StepCell::Instrument if step.instrument() < FIRST_CUSTOM_INSTRUMENT => {
            let last_built_in = i32::from(FIRST_CUSTOM_INSTRUMENT) - 1;
            step.set_instrument((i32::from(step.instrument()) + delta).min(last_built_in));
        }
        StepCell::Instrument => {}
        StepCell::Volume => step.set_volume(i32::from(step.volume()) + delta),
        StepCell::Effect => step.set_effect(i32::from(step.effect()) + delta),
    }
}

fn pasted_step(target: Step, source: Step, columns: &RangeInclusive<usize>) -> Step {
    let copied = |cell| {
        STEP_CELLS
            .iter()
            .position(|(column, _, _)| *column == cell)
            .is_some_and(|column| columns.contains(&column))
    };
    let pick = |cell, from_source, from_target| {
        if copied(cell) {
            from_source
        } else {
            from_target
        }
    };
    let empties_note =
        source.is_silent() && (copied(StepCell::Pitch) || copied(StepCell::Instrument));
    let volume = if empties_note {
        0
    } else {
        pick(StepCell::Volume, source.volume(), target.volume())
    };
    Step::new(
        pick(StepCell::Pitch, source.pitch(), target.pitch()),
        pick(
            StepCell::Instrument,
            source.instrument(),
            target.instrument(),
        ),
        volume,
        pick(StepCell::Effect, source.effect(), target.effect()),
    )
    .unwrap_or(target)
}

const ARPEGGIO_GROUP: usize = 4;

/// What PICO-8's tracker shows of a silent Step, measured on PICO-8 0.2.7.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ghost {
    /// Shown empty.
    Hidden,
    /// A slide after a Step with volume, which PICO-8 plays: pitch, instrument and effect.
    Slide,
    /// Read by an arpeggio in its group of 4: pitch, and effect when it has one.
    ArpeggioPitch,
}

pub(super) fn ghost(steps: &[Step], index: usize) -> Ghost {
    let Some(step) = steps.get(index) else {
        return Ghost::Hidden;
    };
    let after_a_note = index
        .checked_sub(1)
        .and_then(|previous| steps.get(previous))
        .is_some_and(|previous| !previous.is_silent());
    let group = index - index % ARPEGGIO_GROUP;
    let in_an_arpeggio_group = steps
        .iter()
        .skip(group)
        .take(ARPEGGIO_GROUP)
        .any(|step| matches!(step.effect(), FX_ARP_FAST | FX_ARP_SLOW));
    if step.effect() == FX_SLIDE && after_a_note {
        Ghost::Slide
    } else if in_an_arpeggio_group {
        Ghost::ArpeggioPitch
    } else {
        Ghost::Hidden
    }
}

pub(super) fn step_texts(step: Step, ghost: Ghost) -> [String; 4] {
    let empty = STEP_CELLS.map(|(_, _, empty)| empty.to_owned());
    let pitch = usize::from(step.pitch());
    let pitch_text = format!("{}{}", NOTE_NAMES[pitch % 12], pitch / 12);
    let [_, empty_instrument, empty_volume, empty_effect] = empty.clone();
    if !step.is_silent() {
        return [
            pitch_text,
            format!("{:X}", step.instrument()),
            step.volume().to_string(),
            step.effect().to_string(),
        ];
    }
    match ghost {
        Ghost::Hidden => empty,
        Ghost::Slide => [
            pitch_text,
            format!("{:X}", step.instrument()),
            empty_volume,
            step.effect().to_string(),
        ],
        Ghost::ArpeggioPitch => {
            let effect = if step.effect() == 0 {
                empty_effect
            } else {
                step.effect().to_string()
            };
            [pitch_text, empty_instrument, empty_volume, effect]
        }
    }
}
