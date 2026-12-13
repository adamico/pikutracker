use super::effects::{self, Arpeggio, Effect, EffectTables};
use super::goat_song::{EditorInfo, GoatSong, Orderlist, PatternRow, VOICES, written_song_name};
use super::instruments::{InstrumentTable, Voicing, VoicingUses};
use super::limits::MAX_TABLE_ROWS;
use super::losses::{HeldVolume, LostEffect};
use super::sfx_instrument::{CustomSounds, custom_sounds};
use super::timing::{FASTEST_TEMPO, TimedRow, timed_rows};
use crate::cart::{CartNote, SFX_NOTES, Sfx};
use crate::export::{CompiledPattern, CompiledSong, SfxOrigin};
use crate::project::{ARPEGGIO_GROUP, PhraseId, Project, SongPlace, arpeggio_group_start};
use crate::synth::{
    FX_ARP_FAST, FX_ARP_SLOW, FX_DROP, FX_FADE_IN, FX_FADE_OUT, FX_SLIDE, FX_VIBRATO,
    arpeggio_ticks_per_pitch,
};
use std::collections::BTreeSet;

const FIRST_NOTE: u8 = 0x60;
pub(super) const PITCH_OFFSET: u8 = 24;
pub(super) const REST: u8 = 0xBD;
const KEYOFF: u8 = 0xBE;
const NO_COMMAND: u8 = 0;
const TEMPO_COMMAND: u8 = 0xF;
const THIS_VOICE_ONLY: u8 = 0x80;
const NO_INSTRUMENT_CHANGE: u8 = 0;

const SILENCE: VoiceRow = VoiceRow {
    note: KEYOFF,
    voicing: None,
    effect: None,
    tempo: Some(FASTEST_TEMPO),
};

const NTSC_TWICE_A_FRAME: EditorInfo = EditorInfo {
    optimize_pulse: true,
    optimize_realtime: true,
    ntsc: true,
    sid_model: SID_6581,
    hard_restart_adsr: 0x0F00,
    multiplier: 2,
};
const SID_6581: u8 = 0;

pub(super) struct Translated {
    pub(super) song: GoatSong,
    pub(super) instruments: InstrumentTable,
    pub(super) played_by: Vec<Option<SfxOrigin>>,
    pub(super) lost_effects: Vec<LostEffect>,
    pub(super) held_volumes: Vec<HeldVolume>,
}

#[derive(Default)]
struct Uses {
    voicings: VoicingUses,
    lost: Vec<LostEffect>,
    held_volumes: Vec<HeldVolume>,
    customs: CustomSounds,
    dropped: BTreeSet<Arpeggio>,
}

impl Uses {
    fn lose(&mut self, played: Played) {
        self.lost.push(LostEffect {
            phrase: played.phrase,
            effect: played.note.effect,
            place: played.place,
        });
    }

    fn keep_volume(&mut self, played: Played, sounding: Sounding) -> u8 {
        if sounding.volume != played.note.volume {
            self.held_volumes.push(HeldVolume {
                phrase: played.phrase,
                place: played.place,
            });
        }
        sounding.volume
    }
}

#[derive(Default)]
struct Patterns {
    rows: Vec<Vec<VoiceRow>>,
    played_by: Vec<Option<SfxOrigin>>,
    uses: Uses,
}

impl Patterns {
    fn number(&mut self, rows: Vec<VoiceRow>, played_by: Option<&SfxOrigin>) -> u8 {
        let index = self
            .rows
            .iter()
            .position(|known| *known == rows)
            .unwrap_or_else(|| {
                self.rows.push(rows);
                self.played_by.push(played_by.cloned());
                self.rows.len() - 1
            });
        u8::try_from(index).unwrap_or(u8::MAX)
    }
}

pub(super) fn goat_song(project: &Project, songs: &[CompiledSong], name: &str) -> Translated {
    let mut customs = custom_sounds(project, songs);
    let mut dropped: BTreeSet<Arpeggio> = BTreeSet::new();
    loop {
        let (translated, last_arpeggio) =
            translation(project, songs, name, customs.clone(), dropped.clone());
        if translated.song.wave_table.len() <= MAX_TABLE_ROWS {
            return translated;
        }
        let largest = customs
            .iter_mut()
            .filter_map(|(instrument, custom)| {
                let rows = custom.rebuilt.as_ref()?.wave.len();
                Some(((rows, *instrument), custom))
            })
            .max_by_key(|(order, _)| *order)
            .map(|(_, custom)| custom);
        match (largest, last_arpeggio) {
            (Some(largest), _) => largest.rebuilt = None,
            (None, Some(arpeggio)) => {
                dropped.insert(arpeggio);
            }
            (None, None) => return translated,
        }
    }
}

fn translation(
    project: &Project,
    songs: &[CompiledSong],
    name: &str,
    customs: CustomSounds,
    dropped: BTreeSet<Arpeggio>,
) -> (Translated, Option<Arpeggio>) {
    let mut patterns = Patterns::default();
    patterns.uses.customs = customs;
    patterns.uses.dropped = dropped;
    let subtunes = songs
        .iter()
        .map(|song| subtune(project, song, &mut patterns))
        .collect();
    let instruments = InstrumentTable::new(&patterns.uses.voicings, &patterns.uses.customs);
    let mut tables = EffectTables::new(instruments.wave_table());
    let written = patterns
        .rows
        .iter()
        .map(|rows| {
            rows.iter()
                .map(|row| row.written(&instruments, &mut tables))
                .collect()
        })
        .collect();
    let last_arpeggio = tables.last_arpeggio();
    let translated = Translated {
        song: GoatSong {
            name: written_song_name(name),
            subtunes,
            instruments: instruments.instruments(),
            wave_table: tables.wave,
            pulse_table: instruments.pulse_table(),
            speed_table: tables.speed,
            patterns: written,
            editor_info: NTSC_TWICE_A_FRAME,
        },
        instruments,
        played_by: patterns.played_by,
        lost_effects: patterns.uses.lost,
        held_volumes: patterns.uses.held_volumes,
    };
    (translated, last_arpeggio)
}

fn subtune(project: &Project, song: &CompiledSong, patterns: &mut Patterns) -> [Orderlist; VOICES] {
    let mut orderlists: [Vec<u8>; VOICES] = Default::default();
    let mut tempos: [Option<u8>; VOICES] = [None; VOICES];
    let mut restart = 0;
    for pattern in &song.patterns {
        if pattern.marks.loop_start {
            restart = orderlists[0].len();
            tempos = [None; VOICES];
        }
        let Some(chain_row) = pattern.chain_row else {
            continue;
        };
        let ticks = project.chain_row_ticks(chain_row.song_row, chain_row.entry);
        for (voice, orderlist) in orderlists.iter_mut().enumerate() {
            let played_by = pattern.sfx[voice].and_then(|index| {
                song.sfx[index]
                    .origins
                    .iter()
                    .find(|origin| origin.chain_row == chain_row && origin.track == voice)
            });
            let rows = voice_rows(
                song,
                pattern,
                voice,
                played_by,
                ticks,
                tempos[voice],
                &mut patterns.uses,
            );
            tempos[voice] = rows
                .iter()
                .rev()
                .find_map(|row| row.tempo)
                .or(tempos[voice]);
            orderlist.push(patterns.number(rows, played_by));
        }
    }
    let loops_back = song
        .patterns
        .last()
        .is_some_and(|pattern| pattern.marks.loop_back && !pattern.marks.stop);
    if !loops_back {
        restart = orderlists[0].len();
        let silence = patterns.number(vec![SILENCE], None);
        for orderlist in &mut orderlists {
            orderlist.push(silence);
        }
    }
    let restart = u8::try_from(restart)
        .ok()
        .filter(|step| usize::from(*step) < orderlists[0].len())
        .unwrap_or(0);
    orderlists.map(|entries| Orderlist { entries, restart })
}

fn voice_rows(
    song: &CompiledSong,
    pattern: &CompiledPattern,
    voice: usize,
    played_by: Option<&SfxOrigin>,
    ticks: u32,
    entry_tempo: Option<u8>,
    uses: &mut Uses,
) -> Vec<VoiceRow> {
    match (pattern.sfx[voice], played_by) {
        (Some(index), Some(origin)) => {
            let sfx = Sfx::new(&song.sfx[index].bytes);
            let notes = |step| {
                played_step(sfx, step).map(|index| Played {
                    note: sfx.note(index),
                    place: origin.place(index),
                    phrase: origin.phrase,
                    index,
                    speed: sfx.speed(),
                    group: arpeggio_group(sfx, index),
                })
            };
            pattern_rows(&timed_rows(sfx.speed(), ticks), notes, entry_tempo, uses)
        }
        _ => pattern_rows(
            &timed_rows(grid_speed(song, pattern), ticks),
            |_| None,
            entry_tempo,
            uses,
        ),
    }
}

fn arpeggio_group(sfx: Sfx, index: usize) -> [u8; ARPEGGIO_GROUP] {
    let start = arpeggio_group_start(index);
    std::array::from_fn(|offset| sfx.note(start + offset).pitch)
}

fn grid_speed(song: &CompiledSong, pattern: &CompiledPattern) -> u8 {
    pattern
        .sfx
        .iter()
        .flatten()
        .map(|index| Sfx::new(&song.sfx[*index].bytes).speed())
        .next()
        .unwrap_or(FASTEST_TEMPO)
}

fn played_step(sfx: Sfx, row: usize) -> Option<usize> {
    let (start, end) = (usize::from(sfx.loop_start()), usize::from(sfx.loop_end()));
    let index = if start < end && row >= end {
        start + (row - start) % (end - start)
    } else {
        row
    };
    if index >= SFX_NOTES || index >= sfx.played_length() {
        return None;
    }
    Some(index).filter(|index| sfx.note(*index).volume > 0)
}

#[derive(Clone, Copy)]
struct Played {
    note: CartNote,
    place: SongPlace,
    phrase: PhraseId,
    index: usize,
    speed: u8,
    group: [u8; ARPEGGIO_GROUP],
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Arpeggiating {
    index: usize,
    effect: u8,
    group: [u8; ARPEGGIO_GROUP],
}

impl Arpeggiating {
    fn goes_on_into(self, played: Played) -> bool {
        self.effect == played.note.effect
            && self.group == played.group
            && self.index + 1 == played.index
            && arpeggio_group_start(self.index) == arpeggio_group_start(played.index)
    }
}

#[derive(Clone, Copy)]
struct Sounding {
    pitch: u8,
    volume: u8,
    moved: bool,
    faded_out: bool,
    arpeggio: Option<Arpeggiating>,
}

#[derive(Clone, Copy)]
struct StepTicks {
    ticks: u32,
    rows: u32,
}

fn step_ticks(timed: &[TimedRow], index: usize) -> StepTicks {
    let rows = 1 + timed[index + 1..]
        .iter()
        .take_while(|row| row.step.is_none())
        .count();
    StepTicks {
        ticks: timed[index..index + rows]
            .iter()
            .map(|row| u32::from(row.tempo))
            .sum(),
        rows: u32::try_from(rows).expect("a step's rows fit a pattern"),
    }
}

fn pattern_rows(
    timed: &[TimedRow],
    note_at: impl Fn(usize) -> Option<Played>,
    entry_tempo: Option<u8>,
    uses: &mut Uses,
) -> Vec<VoiceRow> {
    let mut sounding: Option<Sounding> = None;
    let mut tempo = None;
    timed
        .iter()
        .enumerate()
        .map(|(index, timed_row)| {
            let mut played_here = None;
            let mut row = match timed_row.step.map(&note_at) {
                None => quiet_row(REST),
                Some(None) => {
                    let note = if index == 0 || sounding.is_some() {
                        KEYOFF
                    } else {
                        REST
                    };
                    sounding = None;
                    quiet_row(note)
                }
                Some(Some(played)) => {
                    let (row, next) = played_row(played, sounding, step_ticks(timed, index), uses);
                    sounding = next;
                    played_here = Some(played);
                    row
                }
            };
            let carried_in =
                index == 0 && entry_tempo == Some(timed_row.tempo) && row.effect.is_some();
            if carried_in {
                tempo = entry_tempo;
            }
            if tempo != Some(timed_row.tempo) {
                tempo = Some(timed_row.tempo);
                row.tempo = tempo;
                if row.effect.take().is_some()
                    && let Some(played) = played_here.filter(|played| played.note.effect != 0)
                {
                    uses.lose(played);
                    if let Some(sounding) = &mut sounding {
                        sounding.arpeggio = None;
                    }
                }
            }
            row
        })
        .collect()
}

fn played_row(
    played: Played,
    sounding: Option<Sounding>,
    step: StepTicks,
    uses: &mut Uses,
) -> (VoiceRow, Option<Sounding>) {
    let note = played.note;
    let held = sounding.filter(|sounding| sounding.arpeggio.is_none() && !sounding.faded_out);
    let holds = held.is_some_and(|held| held.pitch == note.pitch);
    let moved = held.is_some_and(|held| held.moved);
    let after = |moved, volume| {
        Some(Sounding {
            pitch: note.pitch,
            volume,
            moved,
            faded_out: false,
            arpeggio: None,
        })
    };
    let rest = |effect| VoiceRow {
        effect,
        ..quiet_row(REST)
    };
    match note.effect {
        FX_VIBRATO if let Some(held) = held.filter(|_| holds) => {
            let volume = uses.keep_volume(played, held);
            (rest(Some(Effect::Vibrato)), after(true, volume))
        }
        FX_VIBRATO => (
            new_note(played, step, Some(Effect::Vibrato), uses),
            after(true, note.volume),
        ),
        FX_SLIDE if let Some(held) = held.filter(|_| holds) => {
            let volume = uses.keep_volume(played, held);
            (rest(moved.then_some(Effect::Tie)), after(false, volume))
        }
        FX_SLIDE => {
            if let Some(held) = held {
                let slide = effects::slide(held.pitch, note.pitch, step.ticks - step.rows);
                let row = VoiceRow {
                    note: note_byte(note.pitch),
                    ..rest(Some(slide))
                };
                let volume = uses.keep_volume(played, held);
                (row, after(false, volume))
            } else {
                uses.lose(played);
                (
                    new_note(played, step, None, uses),
                    after(false, note.volume),
                )
            }
        }
        FX_DROP if !note.custom => {
            let drop = effects::drop(note.pitch, step.ticks, step.ticks - step.rows - 1);
            (
                new_note(played, step, Some(drop), uses),
                after(true, note.volume),
            )
        }
        FX_FADE_IN => (
            new_note(played, step, None, uses),
            after(false, note.volume),
        ),
        FX_FADE_OUT => {
            let faded_out = Sounding {
                pitch: note.pitch,
                volume: note.volume,
                moved: false,
                faded_out: true,
                arpeggio: None,
            };
            (new_note(played, step, None, uses), Some(faded_out))
        }
        FX_ARP_FAST | FX_ARP_SLOW => {
            let continued = sounding.filter(|sounding| {
                sounding
                    .arpeggio
                    .is_some_and(|before| before.goes_on_into(played))
            });
            let (row, volume) = match continued {
                Some(before) => (quiet_row(REST), uses.keep_volume(played, before)),
                None => match arpeggio(played, step, uses) {
                    Some(arpeggio) => (
                        new_note(played, step, Some(Effect::Arpeggio(arpeggio)), uses),
                        note.volume,
                    ),
                    None => {
                        uses.lose(played);
                        return (
                            new_note(played, step, None, uses),
                            after(false, note.volume),
                        );
                    }
                },
            };
            let next = Sounding {
                pitch: note.pitch,
                volume,
                moved: true,
                faded_out: false,
                arpeggio: Some(Arpeggiating {
                    index: played.index,
                    effect: note.effect,
                    group: played.group,
                }),
            };
            (row, Some(next))
        }
        _ if let Some(held) = held.filter(|_| holds) => {
            let volume = uses.keep_volume(played, held);
            (rest(moved.then_some(Effect::Tie)), after(false, volume))
        }
        _ => (
            new_note(played, step, None, uses),
            after(false, note.volume),
        ),
    }
}

fn arpeggio(played: Played, step: StepTicks, uses: &Uses) -> Option<Arpeggio> {
    let speed = played.speed.max(1);
    let ticks_per_pitch = u32::try_from(arpeggio_ticks_per_pitch(
        played.note.effect,
        i32::from(speed),
    ))
    .expect("an arpeggio's ticks per pitch fit");
    let start_tick = u32::try_from(played.index).expect("a step index fits") * u32::from(speed);
    let voicing = Voicing::of(played.note, step.ticks);
    let arpeggio = Arpeggio::new(
        voicing.sound().wave(&uses.customs),
        played.note.pitch,
        played.group,
        start_tick,
        ticks_per_pitch,
    );
    (!uses.dropped.contains(&arpeggio)).then_some(arpeggio)
}

fn new_note(played: Played, step: StepTicks, effect: Option<Effect>, uses: &mut Uses) -> VoiceRow {
    let voicing = Voicing::of(played.note, step.ticks);
    uses.voicings.record(voicing, played.place);
    VoiceRow {
        note: note_byte(played.note.pitch),
        voicing: Some(voicing),
        effect,
        tempo: None,
    }
}

const fn note_byte(pitch: u8) -> u8 {
    FIRST_NOTE + PITCH_OFFSET + pitch
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct VoiceRow {
    note: u8,
    voicing: Option<Voicing>,
    effect: Option<Effect>,
    tempo: Option<u8>,
}

impl VoiceRow {
    fn written(self, instruments: &InstrumentTable, tables: &mut EffectTables) -> PatternRow {
        let (command, data) = match (self.tempo, self.effect) {
            (Some(tempo), _) => (TEMPO_COMMAND, THIS_VOICE_ONLY | tempo),
            (None, Some(effect)) => tables.command(effect),
            (None, None) => (NO_COMMAND, 0),
        };
        PatternRow {
            note: self.note,
            instrument: self
                .voicing
                .map_or(NO_INSTRUMENT_CHANGE, |voicing| instruments.number(voicing)),
            command,
            data,
        }
    }
}

const fn quiet_row(note: u8) -> VoiceRow {
    VoiceRow {
        note,
        voicing: None,
        effect: None,
        tempo: None,
    }
}
