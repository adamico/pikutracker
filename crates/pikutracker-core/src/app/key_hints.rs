use super::{Action, Direction, KeyContext};
use crate::keymap::{HINT_GAP, KeyHint, Keymap};

pub(super) const UP_DOWN: [Action; 2] =
    [Action::Move(Direction::Up), Action::Move(Direction::Down)];
pub(super) const CONFIRM: [Action; 1] = [Action::Confirm];
const CANCEL: [Action; 1] = [Action::Cancel];
const CART: [Action; 1] = [Action::ToggleCart];
pub(super) const PICK: &str = "PICK";
pub(super) const CHOOSE: &str = "CHOOSE";
const TYPE_A_NAME: &str = "TYPE A NAME";
const EDIT_CLAIM: &str = "EDIT CLAIM";
const PICKS_ONE: &str = "PICKS ONE";
const GO_TO_NOTE: &str = "GO TO NOTE";
const GO_TO_SONG: &str = "GO TO SONG";
const GO_TO_PHRASE: &str = "GO TO PHRASE";
const GO_TO_INSTRUMENT: &str = "GO TO INSTRUMENT";

pub(super) fn asked(keymap: &Keymap, context: KeyContext, question: &str, answer: &str) -> String {
    format!("{question}{HINT_GAP}{}", answers(keymap, context, answer))
}

pub(super) fn asked_or_declined(
    keymap: &Keymap,
    question: &str,
    answer: &str,
    declined: &str,
) -> String {
    let answers = keymap.hint_line(
        KeyContext::Navigation,
        &[
            KeyHint::labelled(&CONFIRM, answer),
            KeyHint::labelled(&CANCEL, declined),
        ],
    );
    format!("{question}{HINT_GAP}{answers}")
}

fn answers(keymap: &Keymap, context: KeyContext, answer: &str) -> String {
    keymap.hint_line(
        context,
        &[
            KeyHint::labelled(&CONFIRM, answer),
            KeyHint::named(&Action::Cancel),
        ],
    )
}

pub(super) fn open_list_keys(keymap: &Keymap) -> String {
    list_keys(keymap, KeyContext::Navigation)
}

pub(super) fn save_list_keys(keymap: &Keymap) -> String {
    format!(
        "{TYPE_A_NAME}{HINT_GAP}{}",
        list_keys(keymap, KeyContext::FileName)
    )
}

fn list_keys(keymap: &Keymap, context: KeyContext) -> String {
    format!(
        "{}{HINT_GAP}{}",
        keymap.hint_line(context, &[KeyHint::labelled(&UP_DOWN, PICK)]),
        answers(keymap, context, CHOOSE)
    )
}

pub(super) fn log_pointer(keymap: &Keymap) -> String {
    let hint = keymap.hint_line(
        KeyContext::Navigation,
        &[KeyHint::named(&Action::ToggleLog)],
    );
    format!("{HINT_GAP}{hint}")
}

pub(super) fn picks_one(keymap: &Keymap) -> String {
    keymap.hint_line(
        KeyContext::ClaimText,
        &[KeyHint::labelled(&CONFIRM, PICKS_ONE)],
    )
}

fn edit_claim_hint(keymap: &Keymap) -> String {
    keymap.hint_line(
        KeyContext::Navigation,
        &[KeyHint::labelled(&CART, EDIT_CLAIM)],
    )
}

pub(super) struct ExportFailureHints {
    pub edit_claim: String,
    pub go_to_note: String,
    pub go_to_song: String,
    pub go_to_phrase: String,
}

pub(super) fn export_failure_hints(keymap: &Keymap) -> ExportFailureHints {
    let confirm = |label| {
        keymap.hint_line(
            KeyContext::Navigation,
            &[KeyHint::labelled(&CONFIRM, label)],
        )
    };
    ExportFailureHints {
        edit_claim: edit_claim_hint(keymap),
        go_to_note: confirm(GO_TO_NOTE),
        go_to_song: confirm(GO_TO_SONG),
        go_to_phrase: confirm(GO_TO_PHRASE),
    }
}

pub(super) struct LossHints {
    pub go_to_note: String,
    pub go_to_song: String,
    pub go_to_phrase: String,
    pub go_to_instrument: String,
}

pub(super) fn loss_hints(keymap: &Keymap) -> LossHints {
    let confirm = |label| {
        keymap.hint_line(
            KeyContext::Navigation,
            &[KeyHint::labelled(&CONFIRM, label)],
        )
    };
    LossHints {
        go_to_note: confirm(GO_TO_NOTE),
        go_to_song: confirm(GO_TO_SONG),
        go_to_phrase: confirm(GO_TO_PHRASE),
        go_to_instrument: confirm(GO_TO_INSTRUMENT),
    }
}

pub(super) fn help_hint(keymap: &Keymap) -> String {
    keymap.hint_line(
        KeyContext::Navigation,
        &[KeyHint::named(&Action::ToggleHelp)],
    )
}
