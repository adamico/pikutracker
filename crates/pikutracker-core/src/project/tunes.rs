use super::{Project, SONG_ROWS};
use std::ops::RangeInclusive;

pub const MAX_TUNE_NAME: usize = 14;

pub const fn is_tune_name_char(ch: char) -> bool {
    ch.is_ascii_lowercase() || ch.is_ascii_digit() || matches!(ch, '_' | '-')
}

pub fn is_tune_name(name: &str) -> bool {
    !name.is_empty() && name.chars().count() <= MAX_TUNE_NAME && name.chars().all(is_tune_name_char)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tune {
    number: usize,
    first_row: usize,
    last_row: usize,
}

impl Tune {
    pub const fn number(self) -> usize {
        self.number
    }

    pub const fn first_row(self) -> usize {
        self.first_row
    }

    pub const fn last_row(self) -> usize {
        self.last_row
    }

    pub const fn rows(self) -> RangeInclusive<usize> {
        self.first_row..=self.last_row
    }

    pub const fn contains(self, row: usize) -> bool {
        self.first_row <= row && row <= self.last_row
    }
}

impl Project {
    pub fn tunes(&self) -> Vec<Tune> {
        let tunes = self.tunes_by_marks();
        if tunes.iter().any(|&tune| self.loops_back_before(tune)) {
            let first = tunes.first().map(|tune| tune.first_row);
            let last = tunes.last().map(|tune| tune.last_row);
            return first
                .zip(last)
                .map(|(first_row, last_row)| Tune {
                    number: 1,
                    first_row,
                    last_row,
                })
                .into_iter()
                .collect();
        }
        tunes
    }

    pub fn tune_at(&self, row: usize) -> Option<Tune> {
        self.tunes().into_iter().find(|tune| tune.contains(row))
    }

    pub fn tune_name(&self, row: usize) -> Option<&str> {
        self.tune_names.get(row)?.as_deref()
    }

    pub fn numbered_tune_name(&self, tune: Tune) -> String {
        match self.tune_name(tune.first_row) {
            Some(name) => format!("{}_{name}", tune.number),
            None => tune.number.to_string(),
        }
    }

    pub fn set_tune_name(&mut self, row: usize, name: Option<String>) {
        self.tune_names[row] = name.filter(|name| is_tune_name(name));
    }

    pub fn drop_tune_names_off_tune_starts(&mut self) {
        if self.tune_names.iter().all(Option::is_none) {
            return;
        }
        let starts: Vec<usize> = self.tunes().iter().map(|tune| tune.first_row).collect();
        for (row, name) in self.tune_names.iter_mut().enumerate() {
            if !starts.contains(&row) {
                *name = None;
            }
        }
    }

    fn tunes_by_marks(&self) -> Vec<Tune> {
        let mut tunes = Vec::new();
        let mut first_row = None;
        for row in 0..SONG_ROWS {
            if self.song_row_is_empty(row) {
                if let Some(first_row) = first_row.take() {
                    tunes.push(Tune {
                        number: tunes.len() + 1,
                        first_row,
                        last_row: row - 1,
                    });
                }
                continue;
            }
            let first = *first_row.get_or_insert(row);
            let marks = self.song_row_marks(row);
            if marks.stop || marks.loop_back {
                tunes.push(Tune {
                    number: tunes.len() + 1,
                    first_row: first,
                    last_row: row,
                });
                first_row = None;
            }
        }
        if let Some(first_row) = first_row {
            tunes.push(Tune {
                number: tunes.len() + 1,
                first_row,
                last_row: SONG_ROWS - 1,
            });
        }
        tunes
    }

    fn loops_back_before(&self, tune: Tune) -> bool {
        let marks = self.song_row_marks(tune.last_row);
        marks.loop_back
            && !marks.stop
            && self.loop_start_at_or_before(tune.last_row).unwrap_or(0) < tune.first_row
    }
}
