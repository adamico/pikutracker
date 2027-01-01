use super::filtered_instrument::FilteredInstrument;
use super::played::spare_instrument;
use super::slices::Slices;
use super::split::Splits;
use crate::project::{Project, Tune};

pub(super) struct PreparedProject<'a> {
    pub(super) project: &'a Project,
    pub(super) slices: Slices,
    pub(super) splits: Splits,
    pub(super) spare_instrument: FilteredInstrument,
}

impl<'a> PreparedProject<'a> {
    pub(super) fn of(project: &'a Project, tunes: &[Tune]) -> Self {
        Self {
            slices: Slices::of(project, tunes),
            splits: Splits::of(project, tunes),
            spare_instrument: spare_instrument(project, tunes),
            project,
        }
    }

    pub(super) fn unprepared(project: &'a Project) -> Self {
        Self {
            project,
            slices: Slices::default(),
            splits: Splits::default(),
            spare_instrument: spare_instrument(project, &[]),
        }
    }
}
