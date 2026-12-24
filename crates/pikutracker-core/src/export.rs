use crate::cart::{
    Cart, CartError, EDITOR_MODE_BIT, FILTERS_BYTE, LOOP_END_BYTE, LOOP_START_BYTE, SFX_BYTES,
    SLOTS, SPEED_BYTE, WAVEFORM_INSTRUMENT_BIT, note_word,
};
use crate::project::{
    ChainEntry, ChainRowPlace, Claim, CustomInstrument, Filters, InstrumentSound, MAX_LOOP_START,
    MAX_PITCH, MAX_STEPS, Phrase, PhraseId, Project, SongPlace, SongRowMarks, TRACKS,
    custom_instrument_of_slot, slot_of_custom_instrument,
};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::ops::{Range, RangeInclusive};

const FULL_LENGTH: usize = 32;

const NOIZ_BIT: u8 = 0x02;
const BUZZ_BIT: u8 = 0x04;
const DETUNE_UNIT: u8 = 8;
const REVERB_UNIT: u8 = 24;
const DAMPEN_UNIT: u8 = 72;

const WAVEFORM_SPEED: u8 = 16;

const LOOP_START_CHANNEL: usize = 0;
const LOOP_BACK_CHANNEL: usize = 1;
const STOP_CHANNEL: usize = 2;
const FLAG: u8 = 0x80;
const FIRST_DISABLED_CHANNEL_BYTE: u8 = 0x41;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportFailure {
    EmptyClaim,
    BadClaim,
    EmptySong,
    NothingToExport,
    TooFewSfx {
        needed: usize,
        claimed: usize,
    },
    TooFewPatterns {
        needed: usize,
        claimed: usize,
    },
    NoteOutOfRange {
        phrase: u8,
        step: usize,
        track: usize,
        song_row: usize,
        chain_row: usize,
    },
    MissingInstrumentSlot {
        instrument: u8,
        slot: u8,
    },
    ChainRowTooLong {
        phrase: u8,
        steps: usize,
        track: usize,
        song_row: usize,
        chain_row: usize,
    },
    UnreadableCart(CartError),
}

impl fmt::Display for ExportFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyClaim => write!(
                formatter,
                "THIS PROJECT CLAIMS NO SFX OR PATTERNS, SO THERE IS NOWHERE TO WRITE"
            ),
            Self::BadClaim => write!(formatter, "THE CLAIM NAMES SLOTS A CART DOES NOT HAVE"),
            Self::EmptySong => write!(formatter, "THE SONG IS EMPTY"),
            Self::NothingToExport => write!(formatter, "NOTHING TO EXPORT"),
            Self::TooFewSfx { needed, claimed } => {
                write!(formatter, "NEEDS {needed} SFX, THE CLAIM HAS {claimed}")
            }
            Self::TooFewPatterns { needed, claimed } => {
                write!(
                    formatter,
                    "NEEDS {needed} PATTERNS, THE CLAIM HAS {claimed}"
                )
            }
            Self::NoteOutOfRange {
                phrase,
                step,
                track,
                ..
            } => write!(
                formatter,
                "PHRASE {phrase:02X} STEP {step:02X} ON T{} IS OUTSIDE C-0 TO D#5",
                track + 1
            ),
            Self::MissingInstrumentSlot { instrument, slot } => write!(
                formatter,
                "INSTRUMENT {instrument:X} NEEDS SFX {slot:02X}, WHICH THE CLAIM LACKS"
            ),
            Self::ChainRowTooLong {
                phrase,
                steps,
                track,
                ..
            } => write!(
                formatter,
                "PHRASE {phrase:02X} ON T{} SETS A CHAIN ROW OF {steps:02X} STEPS, PICO-8 PLAYS AT MOST {MAX_LOOP_START:02X}",
                track + 1
            ),
            Self::UnreadableCart(error) => write!(formatter, "CANNOT READ THE CART: {error}"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Exported {
    pub cart_bytes: Vec<u8>,
    pub claimed_bytes_hash: String,
    pub sfx_count: usize,
    pub pattern_count: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ending {
    Len,
    Loop { start: u8, end: u8 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SfxOrigin {
    pub phrase: PhraseId,
    pub transpose: i8,
    pub steps: Range<usize>,
    pub chain_row: ChainRowPlace,
    pub track: usize,
}

impl SfxOrigin {
    pub const fn place(&self, step_index: usize) -> SongPlace {
        SongPlace {
            chain_row: self.chain_row,
            track: self.track,
            step_index,
        }
    }
}

pub(crate) fn first_in_song_order<T, K: PartialEq>(
    items: impl IntoIterator<Item = T>,
    place: impl Fn(&T) -> SongPlace,
    key: impl Fn(&T) -> K,
) -> Vec<T> {
    let mut items: Vec<T> = items.into_iter().collect();
    items.sort_by_key(|item| place(item).song_order());
    let mut kept: Vec<T> = Vec::new();
    for item in items {
        if !kept.iter().any(|listed| key(listed) == key(&item)) {
            kept.push(item);
        }
    }
    kept
}

pub(crate) fn first_plays<'a>(
    origins: impl IntoIterator<Item = &'a SfxOrigin>,
) -> Vec<&'a SfxOrigin> {
    first_in_song_order(origins, |origin| origin.place(0), |origin| origin.phrase)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompiledSfx {
    pub bytes: [u8; SFX_BYTES],
    pub origins: Vec<SfxOrigin>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CompiledPattern {
    pub sfx: [Option<usize>; TRACKS],
    pub marks: SongRowMarks,
    pub chain_row: Option<ChainRowPlace>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CompiledSong {
    pub instruments: BTreeMap<u8, [u8; SFX_BYTES]>,
    pub sfx: Vec<CompiledSfx>,
    pub patterns: Vec<CompiledPattern>,
}

impl CompiledSong {
    fn sfx_index(&mut self, bytes: [u8; SFX_BYTES], origin: SfxOrigin) -> usize {
        let index = self
            .sfx
            .iter()
            .position(|known| known.bytes == bytes)
            .unwrap_or_else(|| {
                self.sfx.push(CompiledSfx {
                    bytes,
                    origins: Vec::new(),
                });
                self.sfx.len() - 1
            });
        self.sfx[index].origins.push(origin);
        index
    }
}

fn claim_is_valid(claim: &Claim) -> bool {
    let exists = |slot: u8| usize::from(slot) < SLOTS;
    claim.sfx.iter().all(|slot| exists(*slot))
        && claim
            .first_and_last_pattern
            .is_none_or(|(first, last)| first <= last && exists(last))
}

fn without_repeats(claim: &Claim) -> Claim {
    let mut seen = BTreeSet::new();
    Claim {
        sfx: claim
            .sfx
            .iter()
            .copied()
            .filter(|slot| seen.insert(*slot))
            .collect(),
        first_and_last_pattern: claim.first_and_last_pattern,
    }
}

struct ClaimedSlots {
    sfx: Vec<u8>,
    patterns: Vec<u8>,
}

impl ClaimedSlots {
    fn of(claim: &Claim) -> Self {
        let sfx: Vec<u8> = claim
            .sfx
            .iter()
            .copied()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let patterns = claim
            .first_and_last_pattern
            .map_or(Vec::new(), |(first, last)| (first..=last).collect());
        Self { sfx, patterns }
    }
}

pub fn export(
    project: &Project,
    claim: &Claim,
    original: &[u8],
) -> Result<Exported, Vec<ExportFailure>> {
    let mut failures = Vec::new();
    let claim = &without_repeats(claim);
    let claim_is_empty = claim.sfx.is_empty() && claim.first_and_last_pattern.is_none();
    if claim_is_empty {
        failures.push(ExportFailure::EmptyClaim);
    }
    let claim_is_valid = claim_is_valid(claim);
    if !claim_is_valid {
        failures.push(ExportFailure::BadClaim);
    }
    let song_patterns = song_patterns(project);
    if song_patterns.is_empty() {
        failures.push(ExportFailure::EmptySong);
    }
    let slots = ClaimedSlots::of(claim);
    let song = compile_song(project, &song_patterns, &mut failures);
    if !claim_is_empty && claim_is_valid {
        check_room(&song, &slots, &mut failures);
    }

    let cart = Cart::read(original);
    if let Err(error) = cart {
        failures.push(ExportFailure::UnreadableCart(error));
    }
    let (Ok(mut cart), true) = (cart, failures.is_empty()) else {
        return Err(failures);
    };

    place_song(&song, &slots, &mut cart);
    let cart_bytes = cart
        .write_claimed(original, claim)
        .map_err(|error| vec![ExportFailure::UnreadableCart(error)])?;
    Ok(Exported {
        cart_bytes,
        claimed_bytes_hash: cart.claimed_bytes_hash(claim),
        sfx_count: song.instruments.len() + song.sfx.len(),
        pattern_count: song.patterns.len(),
    })
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExportNeeds {
    pub sfx: usize,
    pub instrument_slots: Vec<u8>,
    pub patterns: usize,
}

pub fn compile(
    project: &Project,
    song_rows: RangeInclusive<usize>,
) -> Result<CompiledSong, Vec<ExportFailure>> {
    let mut failures = Vec::new();
    let song_patterns = song_row_range_patterns(project, song_rows);
    if song_patterns.iter().all(|place| place.chain_row.is_none()) {
        failures.push(ExportFailure::EmptySong);
    }
    let song = compile_song(project, &song_patterns, &mut failures);
    if failures.is_empty() {
        Ok(song)
    } else {
        Err(failures)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CompiledLoosePhrases {
    pub instruments: BTreeMap<u8, [u8; SFX_BYTES]>,
    pub sfx: Vec<(PhraseId, [u8; SFX_BYTES])>,
}

pub fn compile_loose_phrases(project: &Project) -> CompiledLoosePhrases {
    let loose = project.loose_phrases();
    CompiledLoosePhrases {
        instruments: custom_instruments_played(project, loose.iter().copied()),
        sfx: loose
            .into_iter()
            .map(|id| {
                let phrase = project.phrase(id);
                let ending = if phrase.loops() {
                    Ending::Loop {
                        start: phrase.loop_start(),
                        end: phrase.loop_end(),
                    }
                } else {
                    Ending::Len
                };
                (id, bake_sfx(phrase, 0, ending))
            })
            .collect(),
    }
}

fn custom_instruments_played(
    project: &Project,
    phrases: impl Iterator<Item = PhraseId>,
) -> BTreeMap<u8, [u8; SFX_BYTES]> {
    phrases
        .flat_map(|id| custom_instrument_slots_played(project.phrase(id)))
        .map(|slot| {
            let instrument = project.custom_instrument(custom_instrument_of_slot(slot));
            (slot, instrument_sfx(instrument))
        })
        .collect()
}

pub fn fits_a_new_cart(project: &Project) -> Result<(), Vec<ExportFailure>> {
    let whole_cart = Claim {
        sfx: (0..SLOTS as u8).collect(),
        first_and_last_pattern: Some((0, SLOTS as u8 - 1)),
    };
    export(project, &whole_cart, &Cart::new_cart_bytes()).map(|_| ())
}

pub fn needs(project: &Project) -> ExportNeeds {
    let song = compile_song(project, &song_patterns(project), &mut Vec::new());
    ExportNeeds {
        sfx: song.instruments.len() + song.sfx.len(),
        instrument_slots: song.instruments.keys().copied().collect(),
        patterns: song.patterns.len(),
    }
}

#[derive(Clone, Copy)]
struct SongPattern {
    chain_row: Option<ChainRowPlace>,
    marks: SongRowMarks,
}

fn song_patterns(project: &Project) -> Vec<SongPattern> {
    let Some(last_row) = project.last_played_song_row() else {
        return Vec::new();
    };
    song_row_range_patterns(project, 0..=last_row)
}

fn song_row_range_patterns(
    project: &Project,
    song_rows: RangeInclusive<usize>,
) -> Vec<SongPattern> {
    song_rows
        .flat_map(|song_row| song_row_patterns(project, song_row))
        .collect()
}

fn song_row_patterns(project: &Project, song_row: usize) -> Vec<SongPattern> {
    let mut chain_rows: Vec<Option<ChainRowPlace>> = project
        .played_chain_rows(song_row)
        .map(|entry| Some(ChainRowPlace { song_row, entry }))
        .collect();
    if chain_rows.is_empty() {
        chain_rows.push(None);
    }
    let marks = project.song_row_marks(song_row);
    let last = chain_rows.len() - 1;
    chain_rows
        .into_iter()
        .enumerate()
        .map(|(index, chain_row)| SongPattern {
            chain_row,
            marks: SongRowMarks {
                loop_start: marks.loop_start && index == 0,
                loop_back: marks.loop_back && index == last,
                stop: marks.stop && index == last,
            },
        })
        .collect()
}

pub fn notes_out_of_range(project: &Project) -> Vec<ExportFailure> {
    song_patterns(project)
        .into_iter()
        .filter_map(|pattern| pattern.chain_row)
        .flat_map(|place| (0..TRACKS).map(move |track| (place, track)))
        .filter_map(|(place, track)| {
            let entry = project.chain_row_entry(place.song_row, track, place.entry)?;
            Some(entry_notes_out_of_range(project, entry, place, track))
        })
        .flatten()
        .collect()
}

fn entry_notes_out_of_range(
    project: &Project,
    entry: ChainEntry,
    chain_row: ChainRowPlace,
    track: usize,
) -> impl Iterator<Item = ExportFailure> + '_ {
    project
        .phrase(entry.phrase())
        .out_of_range_steps(entry.transpose())
        .map(move |step| ExportFailure::NoteOutOfRange {
            phrase: entry.phrase().number(),
            step,
            track,
            song_row: chain_row.song_row,
            chain_row: chain_row.entry,
        })
}

fn compile_song(
    project: &Project,
    song_patterns: &[SongPattern],
    failures: &mut Vec<ExportFailure>,
) -> CompiledSong {
    let rows: Vec<Option<ExportedChainRow>> = song_patterns
        .iter()
        .map(|place| Some(ExportedChainRow::of(project, place.chain_row?)))
        .collect();
    let mut song = CompiledSong {
        instruments: custom_instruments_played(
            project,
            rows.iter()
                .flatten()
                .flat_map(|row| row.entries.iter().flatten())
                .map(|entry| entry.phrase()),
        ),
        ..CompiledSong::default()
    };
    for (row, place) in rows.iter().zip(song_patterns) {
        let mut pattern = CompiledPattern {
            sfx: [None; TRACKS],
            marks: place.marks,
            chain_row: place.chain_row,
        };
        let (Some(row), Some(chain_row)) = (row, place.chain_row) else {
            song.patterns.push(pattern);
            continue;
        };
        for (track, played) in row.entries.iter().enumerate() {
            let Some(entry) = *played else {
                continue;
            };
            let phrase = project.phrase(entry.phrase());
            failures.extend(entry_notes_out_of_range(project, entry, chain_row, track));
            let ending = row.ending(project, track);
            if ending == Ending::Len && phrase.length() > usize::from(MAX_LOOP_START) {
                failures.push(ExportFailure::ChainRowTooLong {
                    phrase: entry.phrase().number(),
                    steps: phrase.length(),
                    track,
                    song_row: chain_row.song_row,
                    chain_row: chain_row.entry,
                });
            }
            let sfx = bake_sfx(phrase, entry.transpose(), ending);
            let origin = SfxOrigin {
                phrase: entry.phrase(),
                transpose: entry.transpose(),
                steps: 0..phrase.stored_length(),
                chain_row,
                track,
            };
            pattern.sfx[track] = Some(song.sfx_index(sfx, origin));
        }
        song.patterns.push(pattern);
    }
    song
}

struct ExportedChainRow {
    entries: [Option<ChainEntry>; TRACKS],
    length_track: usize,
    length_track_keeps_its_phrase_loop: bool,
}

impl ExportedChainRow {
    fn of(project: &Project, place: ChainRowPlace) -> Self {
        let ChainRowPlace { song_row, entry } = place;
        let entries = std::array::from_fn(|track| project.chain_row_entry(song_row, track, entry));
        let ticks = project.chain_row_ticks(song_row, entry);
        let loops = |entry: &ChainEntry| project.phrase(entry.phrase()).loops();
        let all_loop = entries.iter().flatten().all(loops);
        let length_track = entries
            .iter()
            .position(|played| {
                played.is_some_and(|entry| {
                    (all_loop || !loops(&entry)) && project.phrase(entry.phrase()).ticks() == ticks
                })
            })
            .expect("a Chain row that plays has an entry that sets its length");
        let speed = |entry: &ChainEntry| project.phrase(entry.phrase()).speed();
        let length_phrase = entries[length_track].map(|entry| project.phrase(entry.phrase()));
        let length_track_keeps_its_phrase_loop = all_loop
            && length_phrase.is_some_and(|phrase| {
                usize::from(phrase.loop_end()) == FULL_LENGTH
                    && entries
                        .iter()
                        .flatten()
                        .all(|entry| speed(entry) <= phrase.speed())
            });
        Self {
            entries,
            length_track,
            length_track_keeps_its_phrase_loop,
        }
    }

    fn ending(&self, project: &Project, track: usize) -> Ending {
        let Some(entry) = self.entries[track] else {
            return Ending::Len;
        };
        let phrase = project.phrase(entry.phrase());
        let length = phrase.length() as u8;
        if self.length_track == track && !self.length_track_keeps_its_phrase_loop {
            Ending::Len
        } else if phrase.loops() {
            Ending::Loop {
                start: phrase.loop_start(),
                end: phrase.loop_end(),
            }
        } else if track < self.length_track {
            Ending::Loop {
                start: length,
                end: length + 1,
            }
        } else {
            Ending::Len
        }
    }
}

fn custom_instrument_slots_played(phrase: &Phrase) -> impl Iterator<Item = u8> + '_ {
    let under_reverb = phrase.filters().reverb() > 0;
    (0..phrase.length())
        .filter(move |&index| under_reverb || phrase.sounds_at(index))
        .map(|index| phrase.step(index))
        .filter_map(|step| slot_of_custom_instrument(step.instrument()))
}

fn instrument_sfx(instrument: Option<&CustomInstrument>) -> [u8; SFX_BYTES] {
    let mut sfx = *Cart::default().sfx_bytes(0);
    match instrument.map(|instrument| &instrument.sound) {
        None => {}
        Some(InstrumentSound::Sfx(instrument)) => {
            for (index, step) in instrument.steps.iter().take(MAX_STEPS).enumerate() {
                let word = note_word(
                    u16::from(step.pitch()),
                    u16::from(step.instrument() & 7),
                    u16::from(step.volume()),
                    u16::from(step.effect()),
                    0,
                );
                set_note(&mut sfx, index, word);
            }
            sfx[FILTERS_BYTE] = filters_byte(instrument.filters);
            sfx[SPEED_BYTE] = instrument.speed;
            if instrument.loop_start < instrument.loop_end {
                sfx[LOOP_START_BYTE] = instrument.loop_start;
                sfx[LOOP_END_BYTE] = instrument.loop_end;
            }
        }
        Some(InstrumentSound::Waveform(wave)) => {
            for (byte, sample) in sfx.iter_mut().zip(wave.samples) {
                *byte = sample as u8;
            }
            let mut filters = Filters::default();
            filters.set_detune(i32::from(wave.detune));
            filters.set_reverb(i32::from(wave.reverb));
            filters.set_dampen(i32::from(wave.dampen));
            sfx[FILTERS_BYTE] = filters_byte(filters);
            sfx[SPEED_BYTE] = WAVEFORM_SPEED + u8::from(wave.bass);
            sfx[LOOP_START_BYTE] = WAVEFORM_INSTRUMENT_BIT;
            sfx[LOOP_END_BYTE] = 0;
        }
    }
    sfx
}

fn bake_sfx(phrase: &Phrase, transpose: i8, ending: Ending) -> [u8; SFX_BYTES] {
    let mut sfx = [0; SFX_BYTES];
    let read = phrase.steps_read_by_arpeggios();
    for (index, read) in read.into_iter().enumerate() {
        let step = phrase.step(index);
        let pitch = (i32::from(step.pitch()) + i32::from(transpose)).clamp(0, MAX_PITCH) as u16;
        let word = if index < phrase.length() {
            let (instrument, custom) = slot_of_custom_instrument(step.instrument())
                .map_or((step.instrument(), 0), |slot| (slot, 1));
            note_word(
                pitch,
                u16::from(instrument),
                u16::from(step.volume()),
                u16::from(step.effect()),
                custom,
            )
        } else if read {
            pitch
        } else {
            0
        };
        set_note(&mut sfx, index, word);
    }
    sfx[FILTERS_BYTE] = filters_byte(phrase.filters());
    sfx[SPEED_BYTE] = phrase.speed();
    match ending {
        Ending::Len if !phrase.loops() => {
            sfx[LOOP_START_BYTE] = phrase.loop_start();
            sfx[LOOP_END_BYTE] = phrase.loop_end();
        }
        Ending::Len if phrase.length() != FULL_LENGTH => {
            sfx[LOOP_START_BYTE] = phrase.length() as u8;
        }
        Ending::Len => {}
        Ending::Loop { start, end } => {
            sfx[LOOP_START_BYTE] = start;
            sfx[LOOP_END_BYTE] = end;
        }
    }
    sfx
}

fn set_note(sfx: &mut [u8; SFX_BYTES], index: usize, word: u16) {
    sfx[index * 2..index * 2 + 2].copy_from_slice(&word.to_le_bytes());
}

fn filters_byte(filters: Filters) -> u8 {
    let switch = |on: bool, bit: u8| if on { bit } else { 0 };
    EDITOR_MODE_BIT
        + switch(filters.noiz(), NOIZ_BIT)
        + switch(filters.buzz(), BUZZ_BIT)
        + filters.detune() * DETUNE_UNIT
        + filters.reverb() * REVERB_UNIT
        + filters.dampen() * DAMPEN_UNIT
}

fn check_room(song: &CompiledSong, slots: &ClaimedSlots, failures: &mut Vec<ExportFailure>) {
    let (sfx_slots, pattern_slots) = (&slots.sfx, &slots.patterns);
    for &slot in song.instruments.keys() {
        if !sfx_slots.contains(&slot) {
            failures.push(ExportFailure::MissingInstrumentSlot {
                instrument: custom_instrument_of_slot(slot),
                slot,
            });
        }
    }
    let needed = song.instruments.len() + song.sfx.len();
    if needed > sfx_slots.len() {
        failures.push(ExportFailure::TooFewSfx {
            needed,
            claimed: sfx_slots.len(),
        });
    }
    if song.patterns.len() > pattern_slots.len() {
        failures.push(ExportFailure::TooFewPatterns {
            needed: song.patterns.len(),
            claimed: pattern_slots.len(),
        });
    }
}

fn place_song(song: &CompiledSong, slots: &ClaimedSlots, cart: &mut Cart) {
    let blank = Cart::default();
    let phrase_slots: Vec<u8> = slots
        .sfx
        .iter()
        .copied()
        .filter(|slot| !song.instruments.contains_key(slot))
        .collect();
    for (&slot, sfx) in &song.instruments {
        cart.set_sfx_bytes(slot, *sfx);
    }
    for (index, &slot) in phrase_slots.iter().enumerate() {
        let sfx = song
            .sfx
            .get(index)
            .map_or(blank.sfx_bytes(slot), |sfx| &sfx.bytes);
        cart.set_sfx_bytes(slot, *sfx);
    }
    for (index, &slot) in slots.patterns.iter().enumerate() {
        let bytes = song.patterns.get(index).map_or_else(
            || blank.pattern_bytes(slot),
            |pattern| pattern_bytes(pattern, &phrase_slots),
        );
        cart.set_pattern_bytes(slot, bytes);
    }
}

fn pattern_bytes(pattern: &CompiledPattern, sfx_slots: &[u8]) -> [u8; TRACKS] {
    let mut bytes = [0; TRACKS];
    for (channel, byte) in bytes.iter_mut().enumerate() {
        *byte = pattern.sfx[channel].map_or(disabled_channel_byte(channel), |sfx| sfx_slots[sfx]);
    }
    let marks = pattern.marks;
    if marks.loop_start {
        bytes[LOOP_START_CHANNEL] |= FLAG;
    }
    if marks.loop_back {
        bytes[LOOP_BACK_CHANNEL] |= FLAG;
    }
    if marks.stop {
        bytes[STOP_CHANNEL] |= FLAG;
    }
    bytes
}

const fn disabled_channel_byte(channel: usize) -> u8 {
    FIRST_DISABLED_CHANNEL_BYTE + channel as u8
}
