use super::{MUSIC_FILE, exported, music_image, new_picotron_cart, note, project_playing};
use pikutracker_core::picotron_cart::{
    MusicImage, PATTERN_CHANNELS, PicotronCart, PicotronInstrument, PicotronParameter,
    PicotronPattern, PicotronRow, PicotronTrack, Section, TRACK_ROWS,
};
use pikutracker_core::picotron_export::{BUILT_IN_INSTRUMENTS, built_in_instrument};
use std::path::PathBuf;

pub const PROBE_MUSIC_FILE: &str = "sfx/0.sfx";
const MUSIC_FILE_METADATA: &str = "pod";
const INSTRUMENT_SLOTS: usize = 64;
const FIRST_PROBE_INSTRUMENT: u8 = 8;
pub const ROOT: usize = 0;
pub const OSCILLATOR: usize = 1;
pub const FULL_TUNE_FROM: u8 = 0x80;
pub const FULL_TUNE_TO: u8 = 0x7F;
const FULL_TUNE_MIDDLE: i16 = 128;

pub struct ProbeEntry {
    pub name: String,
    pub instruments: Vec<u8>,
    pub tracks: Vec<usize>,
    pub pattern: usize,
}

pub struct ProbeCart {
    image: MusicImage,
    next_instrument: u8,
    next_track: usize,
    next_pattern: usize,
    pub entries: Vec<ProbeEntry>,
}

impl ProbeCart {
    pub fn new() -> Self {
        let project = project_playing(&[(0, &[note(24, 0, 5)])], &[[Some(0), None, None, None]]);
        Self {
            image: music_image(&exported(project), MUSIC_FILE),
            next_instrument: FIRST_PROBE_INSTRUMENT,
            next_track: 0,
            next_pattern: 0,
            entries: Vec::new(),
        }
    }

    pub fn instrument(&mut self, name: &str, mut instrument: PicotronInstrument) -> u8 {
        let slot = self.next_instrument;
        instrument.set_name(name);
        self.image.set_instrument(usize::from(slot), &instrument);
        self.next_instrument += 1;
        slot
    }

    pub fn track(&mut self, track: &PicotronTrack) -> usize {
        let index = self.next_track;
        self.image.set_track(index, track);
        self.next_track += 1;
        index
    }

    pub fn pattern(&mut self, tracks: &[usize]) -> usize {
        self.pattern_flowing(tracks, 0)
    }

    pub fn pattern_flowing(&mut self, tracks: &[usize], flow: u8) -> usize {
        let index = self.next_pattern;
        let channels: [u8; PATTERN_CHANNELS] =
            std::array::from_fn(|channel| tracks.get(channel).map_or(0, |&track| track as u8));
        let mask = (1u8 << tracks.len()) - 1;
        self.image
            .set_pattern(index, PicotronPattern::new(channels, flow, mask));
        self.next_pattern += 1;
        index
    }

    pub fn entry(&mut self, name: &str, instruments: &[u8], tracks: &[usize], pattern: usize) {
        self.entries.push(ProbeEntry {
            name: name.to_owned(),
            instruments: instruments.to_vec(),
            tracks: tracks.to_vec(),
            pattern,
        });
    }

    pub fn cart(&self) -> Vec<u8> {
        let mut cart = PicotronCart::read(&new_picotron_cart()).unwrap();
        cart.set_section(Section::binary(
            PROBE_MUSIC_FILE,
            &self.image.to_music_file(MUSIC_FILE_METADATA),
        ));
        cart.write()
    }

    pub fn write_into_probe_dir(&self, cart_name: &str) {
        let directory = std::env::var_os("PROBE_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../probe"));
        std::fs::create_dir_all(&directory).unwrap();
        std::fs::write(directory.join(cart_name), self.cart()).unwrap();
        for entry in &self.entries {
            println!(
                "{:<18} instruments {:?} tracks {:?} pattern {}",
                entry.name, entry.instruments, entry.tracks, entry.pattern
            );
        }
    }

    pub fn assert_every_track_plays_a_named_instrument(&self) {
        let image = music_image(&self.cart(), PROBE_MUSIC_FILE);
        let named = |slot: u8| !image.instrument(usize::from(slot)).name().is_empty();
        for entry in &self.entries {
            for &track in &entry.tracks {
                let played: Vec<u8> = image.track(track).rows[..TRACK_ROWS]
                    .iter()
                    .filter(|row| row.instrument != PicotronRow::EMPTY)
                    .map(|row| row.instrument)
                    .collect();
                assert!(!played.is_empty(), "{}", entry.name);
                assert!(played.iter().all(|&slot| named(slot)), "{}", entry.name);
            }
        }
    }
}

pub fn probe_instrument(cart: &[u8], name: &str) -> PicotronInstrument {
    let image = music_image(cart, PROBE_MUSIC_FILE);
    (0..INSTRUMENT_SLOTS)
        .map(|slot| image.instrument(slot))
        .find(|instrument| instrument.name() == name)
        .unwrap_or_else(|| panic!("no instrument named {name}"))
}

pub fn built_in(slot: u8) -> PicotronInstrument {
    built_in_instrument(&BUILT_IN_INSTRUMENTS[usize::from(slot)])
}

pub fn on_envelope(flags: u8, range_start: u8, value: u8, envelope: usize) -> PicotronParameter {
    PicotronParameter {
        flags: flags | PicotronParameter::OBSERVES_ENVELOPE,
        value,
        range_start,
        envelope_index: envelope as u8,
        scale: 0,
    }
}

pub fn full_tune(envelope: usize) -> PicotronParameter {
    on_envelope(
        PicotronParameter::ADD | PicotronParameter::QUANTIZED,
        FULL_TUNE_FROM,
        FULL_TUNE_TO,
        envelope,
    )
}

pub fn full_range_levels(semitones: &[i8]) -> Vec<u8> {
    semitones
        .iter()
        .map(|&offset| (i16::from(offset) + FULL_TUNE_MIDDLE) as u8)
        .collect()
}
