use super::overlays::Overlay;
use super::{Action, App};
use crate::project::{MAX_TUNE_NAME, is_tune_name_char};

pub(super) const NAME: &str = "NAME";
const NO_TUNE_HERE: &str = "NO TUNE HERE";

#[derive(Debug)]
pub(super) struct TuneNameEntry {
    number: usize,
    first_row: usize,
    name: String,
    text: String,
}

impl TuneNameEntry {
    fn new(number: usize, first_row: usize, name: &str) -> Self {
        let mut entry = Self {
            number,
            first_row,
            name: name.to_owned(),
            text: String::new(),
        };
        entry.write_question();
        entry
    }

    pub(super) fn text(&self) -> &str {
        &self.text
    }

    fn write_question(&mut self) {
        self.text = format!(
            "TUNE {} NAME: {}_",
            self.number,
            self.name.to_ascii_uppercase()
        );
    }

    fn type_char(&mut self, ch: char) {
        let ch = ch.to_ascii_lowercase();
        if is_tune_name_char(ch) && self.name.chars().count() < MAX_TUNE_NAME {
            self.name.push(ch);
            self.write_question();
        }
    }

    fn backspace(&mut self) {
        self.name.pop();
        self.write_question();
    }
}

impl App {
    pub(super) fn ask_for_tune_name(&mut self) {
        let tunes = self.project.tunes();
        let row = self.song.row();
        let Some((index, tune)) = tunes
            .iter()
            .enumerate()
            .find(|(_, tune)| tune.contains(row))
        else {
            self.remark = Some(NO_TUNE_HERE.into());
            return;
        };
        let name = self.project.tune_name(tune.first_row()).unwrap_or_default();
        self.overlays
            .open(Overlay::TuneNameEntry(TuneNameEntry::new(
                index + 1,
                tune.first_row(),
                name,
            )));
    }

    pub(super) fn use_tune_name_entry(&mut self, action: Action) {
        let Some(entry) = self.overlays.tune_name_entry() else {
            return;
        };
        match action {
            Action::TypeChar(ch) => entry.type_char(ch),
            Action::Backspace => entry.backspace(),
            Action::Confirm => {
                if let Some(entry) = self.overlays.take_tune_name_entry() {
                    let name = Some(entry.name).filter(|name| !name.is_empty());
                    self.project.set_tune_name(entry.first_row, name);
                }
            }
            Action::Cancel => self.overlays.close_tune_name_entry(),
            _ => {}
        }
    }
}
