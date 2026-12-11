use super::goat_song::GoatInstrument;
use crate::cart::CartNote;
use crate::project::{MAX_VOLUME, SongPlace, custom_instrument_of_slot};
use std::collections::BTreeMap;

const TRIANGLE_INSTRUMENT: u8 = 0;
const LOUDEST_SUSTAIN: u32 = 0xF;
const TRIANGLE_WAVE: [(u8, u8); 2] = [(0x11, 0x00), (0xFF, 0x00)];
const TRIANGLE: GoatInstrument = GoatInstrument {
    attack_decay: 0x00,
    sustain_release: 0xF0,
    wave_pointer: 1,
    gate_timer: 2,
    first_wave: 0x09,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Sound {
    instrument: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Voicing {
    sound: Sound,
    volume: u8,
}

impl Voicing {
    pub(super) const fn of(note: CartNote) -> Self {
        let instrument = if note.custom {
            custom_instrument_of_slot(note.instrument)
        } else {
            note.instrument
        };
        Self {
            sound: Sound { instrument },
            volume: note.volume,
        }
    }

    fn loudest(sound: Sound) -> Self {
        Self {
            sound,
            volume: u8::try_from(MAX_VOLUME).expect("volumes fit a byte"),
        }
    }

    fn instrument(self) -> GoatInstrument {
        GoatInstrument {
            sustain_release: sustain_level(self.volume) << 4,
            ..TRIANGLE
        }
    }
}

fn sustain_level(volume: u8) -> u8 {
    let loudest = MAX_VOLUME.unsigned_abs();
    let level = (LOUDEST_SUSTAIN * u32::from(volume) + loudest / 2) / loudest;
    u8::try_from(level).expect("a sustain level fits a nibble")
}

#[derive(Clone, Copy, Debug)]
struct Use {
    count: usize,
    first_note: SongPlace,
}

#[derive(Clone, Debug, Default)]
pub(super) struct VoicingUses {
    uses: BTreeMap<Voicing, Use>,
}

impl VoicingUses {
    pub(super) fn record(&mut self, voicing: Voicing, place: SongPlace) {
        let used = self.uses.entry(voicing).or_insert(Use {
            count: 0,
            first_note: place,
        });
        used.count += 1;
        if place.song_order() < used.first_note.song_order() {
            used.first_note = place;
        }
    }
}

#[derive(Clone, Debug)]
pub(super) struct InstrumentTable {
    voicings: Vec<Voicing>,
}

impl InstrumentTable {
    pub(super) fn new(uses: &VoicingUses) -> Self {
        let mut voicings: Vec<Voicing> = uses.uses.keys().copied().collect();
        if voicings.is_empty() {
            voicings.push(Voicing::loudest(Sound {
                instrument: TRIANGLE_INSTRUMENT,
            }));
        }
        Self { voicings }
    }

    pub(super) fn number(&self, voicing: Voicing) -> u8 {
        let index = self
            .voicings
            .iter()
            .position(|known| *known == voicing)
            .expect("every played voicing has an instrument");
        u8::try_from(index + 1).expect("instrument numbers fit a byte")
    }

    pub(super) fn instruments(&self) -> Vec<GoatInstrument> {
        self.voicings
            .iter()
            .map(|voicing| voicing.instrument())
            .collect()
    }

    pub(super) fn wave_table() -> Vec<(u8, u8)> {
        TRIANGLE_WAVE.to_vec()
    }
}
