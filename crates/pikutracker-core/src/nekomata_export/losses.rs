use super::effects::Plan;
use super::filtered_instrument::FilteredInstrument;
use super::played::{PhrasePlay, PlayedEntry, played_entries};
use super::prepared_project::PreparedProject;
use super::slices::steps_past_the_slices;
use super::slides::{loses_volume_on_repeats, steps_losing_a_slide};
use super::timing::steps_started;
use super::tune_list::ListedTune;
use crate::export::first_in_song_order;
use crate::picotron_export::{LossPlace, filter_names};
use crate::player::phrase_reverb_is_heard;
use crate::project::{Filters, InstrumentSound, PhraseId, PhraseStep, Project, SongPlace, Tune};
use std::collections::{BTreeSet, HashMap};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepLoss {
    Arpeggio,
    Slide,
    OutOfTime,
    PastTheSlices,
}

impl StepLoss {
    const ALL: [Self; 4] = [
        Self::Arpeggio,
        Self::Slide,
        Self::OutOfTime,
        Self::PastTheSlices,
    ];

    const fn message(self) -> &'static str {
        match self {
            Self::Arpeggio => "LOSES ITS ARPEGGIO",
            Self::Slide => "LOSES ITS SLIDE",
            Self::OutOfTime => "PLAYS ITS INSTRUMENT OUT OF TIME",
            Self::PastTheSlices => "IS SILENT, TRANSPOSED TOO FAR",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NekomataLoss {
    Filter {
        phrase: PhraseId,
        filter: &'static str,
        first_play: LossPlace,
    },
    CustomInstrumentReverb {
        instrument: u8,
        name: Option<String>,
    },
    Step {
        kind: StepLoss,
        phrase: PhraseId,
        step: usize,
        first_play: LossPlace,
    },
    LeadInReplayed {
        phrase: PhraseId,
        first_play: LossPlace,
    },
    TuneSuffixed {
        tune: usize,
        first_row: usize,
        name: String,
        key: String,
    },
}

fn write_custom_instrument(
    formatter: &mut fmt::Formatter<'_>,
    instrument: u8,
    name: Option<&str>,
) -> fmt::Result {
    write!(formatter, "INSTRUMENT {instrument:X} ")?;
    name.map_or(Ok(()), |name| write!(formatter, "{name} "))
}

impl fmt::Display for NekomataLoss {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Filter { phrase, filter, .. } => {
                write!(formatter, "PHRASE {:02X} LOSES {filter}", phrase.number())
            }
            Self::Step {
                kind, phrase, step, ..
            } => write!(
                formatter,
                "PHRASE {:02X} STEP {step:02X} {}",
                phrase.number(),
                kind.message()
            ),
            Self::LeadInReplayed { phrase, .. } => write!(
                formatter,
                "PHRASE {:02X} REPLAYS ITS LEAD-IN",
                phrase.number()
            ),
            Self::CustomInstrumentReverb { instrument, name } => {
                write_custom_instrument(formatter, *instrument, name.as_deref())?;
                formatter.write_str("LOSES REVERB")
            }
            Self::TuneSuffixed {
                tune, name, key, ..
            } => write!(
                formatter,
                "TUNE {tune} IS LISTED AS {}, {} IS TAKEN",
                key.to_uppercase(),
                name.to_uppercase()
            ),
        }
    }
}

pub(super) type StepsOutOfTime = HashMap<PhraseId, BTreeSet<usize>>;

fn steps_losing(
    prepared: &PreparedProject<'_>,
    kind: StepLoss,
    played: PhrasePlay,
    steps_out_of_time: &StepsOutOfTime,
) -> Vec<usize> {
    let PhrasePlay {
        phrase: id,
        transpose,
        ticks,
    } = played;
    let project = prepared.project;
    let phrase = project.phrase(id);
    let mut steps = match kind {
        StepLoss::Arpeggio => {
            Plan::of(project, phrase, prepared.splits.of_phrase(id)).lost_arpeggios
        }
        StepLoss::Slide => steps_losing_a_slide(project, phrase, transpose, ticks),
        StepLoss::OutOfTime => steps_out_of_time
            .get(&id)
            .into_iter()
            .flatten()
            .copied()
            .collect(),
        StepLoss::PastTheSlices => steps_past_the_slices(project, phrase, transpose, ticks),
    };
    steps.retain(|&step| step < steps_started(ticks, phrase.speed()));
    steps
}

fn lost_filters(filters: Filters) -> Filters {
    let mut lost = Filters::default();
    lost.set_reverb(filters.reverb().into());
    lost
}

fn filter_losses(
    project: &Project,
    phrase: PhraseId,
    first_play: LossPlace,
) -> impl Iterator<Item = NekomataLoss> {
    filter_names(lost_filters(project.phrase(phrase).filters()))
        .into_iter()
        .map(move |filter| NekomataLoss::Filter {
            phrase,
            filter,
            first_play,
        })
}

fn loses_reverb(project: &Project, played: PhrasePlay) -> bool {
    let phrase = project.phrase(played.phrase);
    phrase.filters().reverb() > 0 && phrase_reverb_is_heard(project, phrase, played.ticks)
}

fn first_plays_losing_reverb(project: &Project, tunes: &[Tune]) -> Vec<PlayedEntry> {
    let mut heard: HashMap<(PhraseId, u32), bool> = HashMap::new();
    let losing = played_entries(project, tunes).filter(|played| {
        *heard
            .entry((played.phrase, played.row_ticks))
            .or_insert_with(|| loses_reverb(project, played.play()))
    });
    first_in_song_order(losing, |played| played.place, |played| played.phrase)
}

fn first_plays_of_steps(
    project: &Project,
    tunes: &[Tune],
    steps_losing: impl Fn(PhrasePlay) -> Vec<usize>,
) -> Vec<(PhraseId, SongPlace)> {
    let steps = played_entries(project, tunes).flat_map(|played| {
        steps_losing(played.play())
            .into_iter()
            .map(move |step_index| {
                let place = SongPlace {
                    step_index,
                    ..played.place
                };
                (played.phrase, place)
            })
    });
    first_in_song_order(
        steps,
        |&(_, place)| place,
        |&(phrase, place)| (phrase, place.step_index),
    )
}

pub(super) fn song_losses(
    prepared: &PreparedProject<'_>,
    tunes: &[Tune],
    steps_out_of_time: &StepsOutOfTime,
) -> Vec<NekomataLoss> {
    let project = prepared.project;
    let mut losses: Vec<NekomataLoss> = first_plays_losing_reverb(project, tunes)
        .into_iter()
        .flat_map(|played| filter_losses(project, played.phrase, LossPlace::Song(played.place)))
        .collect();
    for kind in StepLoss::ALL {
        let steps = first_plays_of_steps(project, tunes, |played| {
            steps_losing(prepared, kind, played, steps_out_of_time)
        });
        losses.extend(steps.into_iter().map(|(phrase, place)| NekomataLoss::Step {
            kind,
            phrase,
            step: place.step_index,
            first_play: LossPlace::Song(place),
        }));
    }
    losses
}

pub(super) fn loose_phrase_losses(
    prepared: &PreparedProject<'_>,
    phrase: PhraseId,
    steps_out_of_time: &StepsOutOfTime,
) -> Vec<NekomataLoss> {
    let project = prepared.project;
    let at_step = |step_index| LossPlace::LoosePhrase(PhraseStep { phrase, step_index });
    let played = project.phrase(phrase);
    let play = PhrasePlay::of_loose_phrase(project, phrase);
    let mut losses = Vec::new();
    if loses_reverb(project, play) {
        losses.extend(filter_losses(project, phrase, at_step(0)));
    }
    for kind in StepLoss::ALL {
        let mut steps = steps_losing(prepared, kind, play, steps_out_of_time);
        if kind == StepLoss::Slide && steps.first() != Some(&0) && loses_volume_on_repeats(played) {
            steps.insert(0, 0);
        }
        losses.extend(steps.into_iter().map(|step| NekomataLoss::Step {
            kind,
            phrase,
            step,
            first_play: at_step(step),
        }));
    }
    let has_a_lead_in = played
        .phrase_loop()
        .is_some_and(|repeats| repeats.start > 0);
    if has_a_lead_in {
        losses.push(NekomataLoss::LeadInReplayed {
            phrase,
            first_play: at_step(0),
        });
    }
    losses
}

pub(super) fn custom_instrument_losses(
    project: &Project,
    played: &BTreeSet<FilteredInstrument>,
) -> Vec<NekomataLoss> {
    let instruments: BTreeSet<u8> = played.iter().map(|played| played.instrument()).collect();
    instruments
        .into_iter()
        .filter_map(|instrument| Some((instrument, project.custom_instrument(instrument)?)))
        .filter(|(_, custom)| match &custom.sound {
            InstrumentSound::Sfx(sfx) => sfx.filters.reverb() > 0,
            InstrumentSound::Waveform(wave) => wave.reverb > 0,
        })
        .map(
            |(instrument, custom)| NekomataLoss::CustomInstrumentReverb {
                instrument,
                name: custom.name.clone(),
            },
        )
        .collect()
}

pub(super) fn tune_list_losses(listed: &[ListedTune]) -> Vec<NekomataLoss> {
    listed
        .iter()
        .filter(|listed| listed.is_suffixed())
        .map(|listed| NekomataLoss::TuneSuffixed {
            tune: listed.tune.number(),
            first_row: listed.tune.first_row(),
            name: listed.name.clone(),
            key: listed.key.clone(),
        })
        .collect()
}
