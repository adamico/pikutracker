use super::lua::{Lua, plain_data_file};
use super::names::default_tune_name;
use crate::project::{Project, Tune};

const HEADER: &str = "Tune list written by pikutracker's Nekomata Export: each Tune's first row.";

pub(super) fn tune_list(project: &Project, tunes: &[Tune], first_rows: &[usize]) -> String {
    let fields = tunes.iter().zip(first_rows).map(|(tune, &row)| {
        let name = project
            .tune_name(tune.first_row())
            .map_or_else(|| default_tune_name(tune.number()), str::to_owned);
        (name, Lua::Number(row as f64))
    });
    plain_data_file(HEADER, &Lua::fields(fields))
}
