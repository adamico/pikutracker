use super::lua::{Lua, plain_data_file};
use super::names::default_tune_name;
use crate::project::{Project, Tune};
use std::collections::BTreeSet;

const HEADER: &str = "Tune list written by pikutracker's Nekomata Export: each Tune's first row.";

pub(super) struct ListedTune {
    pub tune: Tune,
    pub name: String,
    pub key: String,
}

impl ListedTune {
    pub fn is_suffixed(&self) -> bool {
        self.key != self.name
    }
}

pub(super) fn listed_tunes(project: &Project, tunes: &[Tune]) -> Vec<ListedTune> {
    let names: Vec<String> = tunes
        .iter()
        .map(|tune| {
            project
                .tune_name(tune.first_row())
                .map_or_else(|| default_tune_name(tune.number()), str::to_owned)
        })
        .collect();
    let mut taken = BTreeSet::new();
    tunes
        .iter()
        .zip(&names)
        .map(|(&tune, name)| {
            let key = if taken.contains(name) {
                (2..)
                    .map(|suffix| format!("{name}_{suffix}"))
                    .find(|key| !taken.contains(key) && !names.contains(key))
                    .unwrap_or_default()
            } else {
                name.clone()
            };
            taken.insert(key.clone());
            ListedTune {
                tune,
                name: name.clone(),
                key,
            }
        })
        .collect()
}

pub(super) fn tune_list(listed: &[ListedTune], first_rows: &[usize]) -> String {
    let fields = listed
        .iter()
        .zip(first_rows)
        .map(|(tune, &row)| (tune.key.clone(), Lua::Number(row as f64)));
    plain_data_file(HEADER, &Lua::fields(fields))
}
