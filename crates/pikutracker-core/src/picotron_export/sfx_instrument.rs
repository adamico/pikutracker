use super::instruments::{
    EXACT, ExactTable, FIRST_OSCILLATOR_NODE, FULL_VOLUME, HALF_OF_PARENT_VOLUME, LOUDEST_VOLUME,
    NOISE_TUNE, ONE_ENTRY, Oscillator, PHASER_BEND, ROOT_NODE, Wavetable, built_in_instrument,
    exact, node, noise_note_volume, write_descriptor, write_exact_descriptor, write_oscillator,
};
use super::losses::{LostPart, filter_names};
use super::translate::VOLUME_SCALE;
use crate::cart::{CartNote, SFX_BYTES, SFX_NOTES, Sfx};
use crate::cart_import::filters_of;
use crate::picotron_cart::{PicotronEnvelope, PicotronInstrument, PicotronKnob, PicotronParameter};
use crate::project::MAX_VOLUME;
use crate::synth::{
    FX_ARP_FAST, FX_ARP_SLOW, FX_DROP, FX_FADE_IN, FX_FADE_OUT, FX_SLIDE, FX_VIBRATO, FixedShape,
    INST_NOISE, INST_PHASER, MIDDLE_KEY,
};
use std::collections::BTreeMap;

fn every_exact_shape_instrument() -> PicotronInstrument {
    let first = FixedShape::ALL[0];
    let mut instrument = built_in_instrument(&exact("", first));
    write_exact_descriptor(
        instrument.bytes_mut(),
        ExactTable::Shape(first).descriptor(FixedShape::ALL.len() as u8),
    );
    instrument
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EnvelopeSlot {
    Tune = 1,
    Vol = 2,
    Wave = 3,
    Fade = 4,
    NoiseTune = 5,
    NoiseVol = 6,
    PhaserVol = 7,
}

impl EnvelopeSlot {
    const fn index(self) -> usize {
        self as usize
    }
}

const WAVE_ON_ENTRIES: [u8; 6] = [2, 45, 88, 130, 173, 216];
const FULL_WAVE_RANGE: (u8, u8) = (0x00, 0xFF);
const LONGEST_SPD_OF_ITS_OWN_TICKS: u8 = 16;
const LONGEST_HEARD_SPD: u8 = 64;
const FULL_TUNE_RANGE: (i8, i8) = (-128, 127);
const ENVELOPE_LEVELS: f32 = 255.0;
const SILENT_LEVEL: u8 = 0;
const FULL_LEVEL: u8 = u8::MAX;

fn on_envelope(envelope: EnvelopeSlot, flags: u8, range: (u8, u8)) -> PicotronParameter {
    PicotronParameter {
        flags: flags | PicotronParameter::OBSERVES_ENVELOPE,
        value: range.1,
        range_start: range.0,
        envelope_index: envelope as u8,
        scale: 0,
    }
}

fn tune_on(envelope: EnvelopeSlot) -> PicotronParameter {
    on_envelope(
        envelope,
        PicotronParameter::ADD | PicotronParameter::QUANTIZED,
        (FULL_TUNE_RANGE.0 as u8, FULL_TUNE_RANGE.1 as u8),
    )
}

fn volume_on(envelope: EnvelopeSlot, full: u8) -> PicotronParameter {
    on_envelope(envelope, PicotronParameter::MULTIPLY, (0, full))
}

const NOISE_OSCILLATOR: Oscillator = Oscillator {
    wavetable: Wavetable::Noise,
    ..EXACT
};

const PHASER_OSCILLATORS: [Oscillator; 2] = [
    Oscillator {
        wavetable: Wavetable::Phaser,
        ..EXACT
    },
    Oscillator {
        wavetable: Wavetable::Phaser,
        bend: PHASER_BEND,
        volume: HALF_OF_PARENT_VOLUME,
        ..EXACT
    },
];

fn add_oscillators(
    instrument: &mut PicotronInstrument,
    oscillators: &[(usize, usize, Oscillator)],
    wavetable: Wavetable,
    table: ExactTable,
) {
    let bytes = instrument.bytes_mut();
    for (index, parent, oscillator) in oscillators {
        write_oscillator(node(bytes, *index), *parent, oscillator);
    }
    write_descriptor(bytes, wavetable, table.descriptor(ONE_ENTRY));
}

fn tune_level(note: CartNote) -> u8 {
    (i16::from(note.pitch) - MIDDLE_KEY - i16::from(FULL_TUNE_RANGE.0)) as u8
}

fn volume_level(note: CartNote) -> u8 {
    (f32::from(note.volume) * ENVELOPE_LEVELS / MAX_VOLUME as f32).round() as u8
}

fn noise_level(note: CartNote) -> u8 {
    let track_volume = noise_note_volume(note.volume * VOLUME_SCALE, note.pitch);
    let loudest_step_volume = MAX_VOLUME as f32 * f32::from(VOLUME_SCALE);
    let oscillator_volume = f32::from(track_volume) / loudest_step_volume * f32::from(FULL_VOLUME);
    (oscillator_volume / f32::from(LOUDEST_VOLUME) * ENVELOPE_LEVELS).round() as u8
}

fn noise_tune_level(note: CartNote) -> u8 {
    tune_level(note).wrapping_add_signed(NOISE_TUNE)
}

fn only_on(wanted: OscillatorGroup, level: fn(CartNote) -> u8) -> impl Fn(CartNote) -> u8 {
    move |note| {
        if note.volume > 0 && oscillator_group(note) == wanted {
            level(note)
        } else {
            0
        }
    }
}

fn is_carried(effect: u8) -> bool {
    matches!(effect, 0 | FX_FADE_IN | FX_FADE_OUT)
}

const EFFECT_PARTS_UP_TO_FADES: [(u8, LostPart); 5] = [
    (FX_SLIDE, LostPart::Slide),
    (FX_VIBRATO, LostPart::Vibrato),
    (FX_DROP, LostPart::Drop),
    (FX_FADE_IN, LostPart::FadeIn),
    (FX_FADE_OUT, LostPart::FadeOut),
];

const ARPEGGIO_PARTS: [(u8, LostPart); 2] = [
    (FX_ARP_FAST, LostPart::ArpFast),
    (FX_ARP_SLOW, LostPart::ArpSlow),
];

fn value_ticks(spd: u8) -> u16 {
    let spd = u16::from(spd);
    match spd {
        0..=16 => spd,
        17..=32 => 2 * spd - 16,
        _ => 4 * spd - 80,
    }
}

fn envelope_speed(speed: u8) -> (u8, bool) {
    if speed <= LONGEST_SPD_OF_ITS_OWN_TICKS {
        return (speed.max(1), true);
    }
    let spd = (LONGEST_SPD_OF_ITS_OWN_TICKS..=LONGEST_HEARD_SPD)
        .min_by_key(|&spd| value_ticks(spd).abs_diff(u16::from(speed)))
        .unwrap_or(LONGEST_HEARD_SPD);
    (spd, value_ticks(spd) == u16::from(speed))
}

fn without_dropped_effect(note: CartNote) -> CartNote {
    if is_carried(note.effect) {
        note
    } else {
        CartNote { effect: 0, ..note }
    }
}

fn fade_levels(effect: u8) -> (u8, u8) {
    match effect {
        FX_FADE_IN => (SILENT_LEVEL, FULL_LEVEL),
        FX_FADE_OUT => (FULL_LEVEL, SILENT_LEVEL),
        _ => (FULL_LEVEL, FULL_LEVEL),
    }
}

fn is_fade(note: CartNote) -> bool {
    note.volume > 0 && matches!(note.effect, FX_FADE_IN | FX_FADE_OUT)
}

struct AskedLevel {
    value_index: usize,
    level: u8,
    asked_by: usize,
}

fn asked_levels(notes: &[CartNote], loop_points: Option<(u8, u8)>) -> Vec<AskedLevel> {
    notes
        .iter()
        .enumerate()
        .filter(|(_, note)| note.volume > 0)
        .flat_map(|(index, note)| {
            let next = match loop_points {
                Some((start, end)) if index + 1 == usize::from(end) => usize::from(start),
                _ => index + 1,
            };
            let (start, end) = fade_levels(note.effect);
            [(index, start), (next, end)].map(|(value_index, level)| AskedLevel {
                value_index,
                level,
                asked_by: index,
            })
        })
        .collect()
}

fn glides_last_note_to_silence_unlike_pico8(
    notes: &[CartNote],
    loop_points: Option<(u8, u8)>,
    fades: Option<[u8; PicotronEnvelope::VALUES]>,
) -> bool {
    let last = notes.get(PicotronEnvelope::VALUES - 1);
    fades.is_some()
        && loop_points.is_none()
        && last.is_some_and(|last| last.volume > 0 && last.effect != FX_FADE_OUT)
}

fn written_fades(
    notes: &mut [CartNote],
    loop_points: Option<(u8, u8)>,
) -> Option<[u8; PicotronEnvelope::VALUES]> {
    let asked = asked_levels(notes, loop_points);
    for silent in asked.iter().filter(|asked| asked.level == SILENT_LEVEL) {
        if asked
            .iter()
            .any(|other| other.value_index == silent.value_index && other.level != SILENT_LEVEL)
        {
            notes[silent.asked_by].effect = 0;
        }
    }
    if !notes.iter().any(|&note| is_fade(note)) {
        return None;
    }
    let asked = asked_levels(notes, loop_points);
    Some(std::array::from_fn(|value_index| {
        asked
            .iter()
            .find(|asked| asked.value_index == value_index)
            .map_or(SILENT_LEVEL, |asked| asked.level)
    }))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OscillatorGroup {
    Shape(FixedShape),
    Noise,
    Phaser,
}

fn oscillator_group(note: CartNote) -> OscillatorGroup {
    match note.instrument {
        INST_NOISE => OscillatorGroup::Noise,
        INST_PHASER => OscillatorGroup::Phaser,
        instrument => OscillatorGroup::Shape(FixedShape::ALL[usize::from(instrument)]),
    }
}

fn exact_shape(note: CartNote) -> Option<FixedShape> {
    match oscillator_group(note) {
        OscillatorGroup::Shape(shape) => Some(shape),
        OscillatorGroup::Noise | OscillatorGroup::Phaser => None,
    }
}

fn shape_volume_level(note: CartNote) -> u8 {
    if exact_shape(note).is_some() {
        volume_level(note)
    } else {
        0
    }
}

fn wave_level(note: CartNote) -> u8 {
    exact_shape(note).map_or(0, |shape| WAVE_ON_ENTRIES[shape as usize])
}

enum Shapes {
    One(FixedShape),
    Several,
}

struct OscillatorGroups {
    shapes: Shapes,
    noise: bool,
    phaser: bool,
}

fn oscillator_groups(audible: &[CartNote]) -> OscillatorGroups {
    let groups: Vec<OscillatorGroup> = audible.iter().map(|&note| oscillator_group(note)).collect();
    let mut shapes = groups.iter().filter_map(|group| match group {
        OscillatorGroup::Shape(shape) => Some(*shape),
        OscillatorGroup::Noise | OscillatorGroup::Phaser => None,
    });
    let first = shapes.next().unwrap_or(FixedShape::Triangle);
    let shapes = if shapes.all(|shape| shape == first) {
        Shapes::One(first)
    } else {
        Shapes::Several
    };
    OscillatorGroups {
        shapes,
        noise: groups.contains(&OscillatorGroup::Noise),
        phaser: groups.contains(&OscillatorGroup::Phaser),
    }
}

pub(super) struct RebuiltSfxInstrument {
    pub(super) instrument: PicotronInstrument,
    pub(super) lost: Vec<LostPart>,
}

struct CarriedSfx<'a> {
    sfx: Sfx<'a>,
    kept: Vec<CartNote>,
    carried: Vec<CartNote>,
    past_envelope: bool,
    loop_points: Option<(u8, u8)>,
    spd: u8,
    exact_speed: bool,
    fades: Option<[u8; PicotronEnvelope::VALUES]>,
    last_note_fades: bool,
}

impl<'a> CarriedSfx<'a> {
    fn of(sfx: Sfx<'a>) -> Self {
        let (spd, exact_speed) = envelope_speed(sfx.speed());
        let notes: Vec<CartNote> = (0..SFX_NOTES).map(|index| sfx.note(index)).collect();
        let envelope_end = PicotronEnvelope::VALUES as u8;
        let loops = sfx.loop_start() < sfx.loop_end();
        let played = if loops {
            usize::from(sfx.loop_end())
        } else {
            notes
                .iter()
                .rposition(|note| note.volume > 0)
                .map_or(0, |last| last + 1)
        };
        let kept = notes[..played.min(PicotronEnvelope::VALUES)].to_vec();
        let mut carried: Vec<CartNote> = kept
            .iter()
            .map(|&note| without_dropped_effect(note))
            .collect();
        let loop_points = (loops && sfx.loop_start() < envelope_end)
            .then(|| (sfx.loop_start(), sfx.loop_end().min(envelope_end)));
        let fades = written_fades(&mut carried, loop_points);
        let last_note_fades =
            glides_last_note_to_silence_unlike_pico8(&carried, loop_points, fades);
        Self {
            sfx,
            kept,
            carried,
            past_envelope: played > PicotronEnvelope::VALUES,
            loop_points,
            spd,
            exact_speed,
            fades,
            last_note_fades,
        }
    }

    fn audible(&self) -> Vec<CartNote> {
        self.carried
            .iter()
            .copied()
            .filter(|note| note.volume > 0)
            .collect()
    }

    fn dropped_effects<'b>(
        &'b self,
        parts: &'b [(u8, LostPart)],
    ) -> impl Iterator<Item = LostPart> + 'b {
        parts.iter().filter_map(|&(effect, part)| {
            self.kept
                .iter()
                .zip(&self.carried)
                .any(|(kept, carried)| {
                    kept.volume > 0 && kept.effect == effect && carried.effect != effect
                })
                .then_some(part)
        })
    }

    fn lost_parts(&self) -> Vec<LostPart> {
        self.dropped_effects(&EFFECT_PARTS_UP_TO_FADES)
            .chain(
                self.last_note_fades
                    .then_some(LostPart::LastEnvelopeNoteFades),
            )
            .chain(self.dropped_effects(&ARPEGGIO_PARTS))
            .chain(
                filter_names(filters_of(self.sfx))
                    .into_iter()
                    .map(LostPart::Filter),
            )
            .chain((!self.exact_speed).then_some(LostPart::Speed))
            .chain(self.past_envelope.then_some(LostPart::NotesPastEnvelope))
            .collect()
    }

    fn envelope(&self, values: [u8; PicotronEnvelope::VALUES]) -> PicotronEnvelope {
        let mut envelope = PicotronEnvelope::data(values, self.spd);
        if let Some((start, end)) = self.loop_points {
            envelope.loop_start = start;
            envelope.loop_end = end;
        }
        envelope
    }

    fn write_levels(
        &self,
        instrument: &mut PicotronInstrument,
        slot: EnvelopeSlot,
        level: impl Fn(CartNote) -> u8,
    ) {
        let values =
            std::array::from_fn(|index| self.carried.get(index).map_or(0, |&note| level(note)));
        instrument.set_envelope(slot.index(), &self.envelope(values));
    }
}

fn shape_oscillator(shapes: Shapes, carried: &CarriedSfx<'_>) -> PicotronInstrument {
    let mut instrument = match shapes {
        Shapes::One(shape) => built_in_instrument(&exact("", shape)),
        Shapes::Several => {
            let mut instrument = every_exact_shape_instrument();
            instrument.set_parameter(
                FIRST_OSCILLATOR_NODE,
                PicotronKnob::Wave,
                on_envelope(EnvelopeSlot::Wave, 0, FULL_WAVE_RANGE),
            );
            carried.write_levels(&mut instrument, EnvelopeSlot::Wave, wave_level);
            instrument
        }
    };
    instrument.set_parameter(
        FIRST_OSCILLATOR_NODE,
        PicotronKnob::Tune,
        tune_on(EnvelopeSlot::Tune),
    );
    carried.write_levels(&mut instrument, EnvelopeSlot::Tune, tune_level);
    instrument.set_parameter(
        FIRST_OSCILLATOR_NODE,
        PicotronKnob::Vol,
        volume_on(EnvelopeSlot::Vol, FULL_VOLUME),
    );
    carried.write_levels(&mut instrument, EnvelopeSlot::Vol, shape_volume_level);
    instrument
}

fn add_noise_oscillator(
    instrument: &mut PicotronInstrument,
    node: usize,
    carried: &CarriedSfx<'_>,
) {
    add_oscillators(
        instrument,
        &[(node, ROOT_NODE, NOISE_OSCILLATOR)],
        Wavetable::Noise,
        ExactTable::Noise,
    );
    instrument.set_parameter(node, PicotronKnob::Tune, tune_on(EnvelopeSlot::NoiseTune));
    carried.write_levels(
        instrument,
        EnvelopeSlot::NoiseTune,
        only_on(OscillatorGroup::Noise, noise_tune_level),
    );
    instrument.set_parameter(
        node,
        PicotronKnob::Vol,
        volume_on(EnvelopeSlot::NoiseVol, LOUDEST_VOLUME),
    );
    carried.write_levels(
        instrument,
        EnvelopeSlot::NoiseVol,
        only_on(OscillatorGroup::Noise, noise_level),
    );
}

fn add_phaser_oscillators(
    instrument: &mut PicotronInstrument,
    node: usize,
    carried: &CarriedSfx<'_>,
) {
    let [first, second] = PHASER_OSCILLATORS;
    add_oscillators(
        instrument,
        &[(node, ROOT_NODE, first), (node + 1, node, second)],
        Wavetable::Phaser,
        ExactTable::Shape(FixedShape::Triangle),
    );
    instrument.set_parameter(node, PicotronKnob::Tune, tune_on(EnvelopeSlot::Tune));
    instrument.set_parameter(
        node,
        PicotronKnob::Vol,
        volume_on(EnvelopeSlot::PhaserVol, FULL_VOLUME),
    );
    carried.write_levels(
        instrument,
        EnvelopeSlot::PhaserVol,
        only_on(OscillatorGroup::Phaser, volume_level),
    );
}

fn add_fades(
    instrument: &mut PicotronInstrument,
    fades: [u8; PicotronEnvelope::VALUES],
    carried: &CarriedSfx<'_>,
) {
    instrument.set_parameter(
        ROOT_NODE,
        PicotronKnob::Vol,
        volume_on(EnvelopeSlot::Fade, FULL_VOLUME),
    );
    instrument.set_envelope(
        EnvelopeSlot::Fade.index(),
        &PicotronEnvelope {
            flags: PicotronEnvelope::LERP,
            ..carried.envelope(fades)
        },
    );
}

pub(super) type RebuiltSfxInstruments = BTreeMap<u8, Option<RebuiltSfxInstrument>>;

pub(super) fn rebuilt_slots(rebuilt: &RebuiltSfxInstruments) -> impl Iterator<Item = u8> + '_ {
    rebuilt
        .iter()
        .filter(|(_, rebuilt)| rebuilt.is_some())
        .map(|(&slot, _)| slot)
}

pub(super) fn rebuilt_sfx_instruments(
    instruments: &BTreeMap<u8, [u8; SFX_BYTES]>,
) -> RebuiltSfxInstruments {
    instruments
        .iter()
        .map(|(&slot, sfx)| (slot, rebuilt_sfx_instrument(Sfx::new(sfx))))
        .collect()
}

fn rebuilt_sfx_instrument(sfx: Sfx<'_>) -> Option<RebuiltSfxInstrument> {
    if sfx.is_waveform_instrument() {
        return None;
    }
    let carried = CarriedSfx::of(sfx);
    let groups = oscillator_groups(&carried.audible());
    let mut instrument = shape_oscillator(groups.shapes, &carried);
    let mut next_node = FIRST_OSCILLATOR_NODE + 1;
    if groups.noise {
        add_noise_oscillator(&mut instrument, next_node, &carried);
        next_node += 1;
    }
    if groups.phaser {
        add_phaser_oscillators(&mut instrument, next_node, &carried);
    }
    if let Some(fades) = carried.fades {
        add_fades(&mut instrument, fades, &carried);
    }
    Some(RebuiltSfxInstrument {
        instrument,
        lost: carried.lost_parts(),
    })
}

const RESTART_COPIES_AFTER: u8 = 8;

pub(super) const fn restart_copy_of(instrument: u8) -> u8 {
    instrument + RESTART_COPIES_AFTER
}
