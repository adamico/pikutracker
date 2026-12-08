use super::{PicotronCartError, Pod, PxuVariant, Userdata};

pub const MUSIC_IMAGE_BYTES: usize = 0x40000;

const PATTERNS_AT: usize = 0x100;
const PATTERN_BYTES: usize = 20;
pub const PATTERN_CHANNELS: usize = 8;
const PATTERN_FLOW_BYTE: usize = 8;
const PATTERN_CHANNEL_MASK_BYTE: usize = 9;
pub const WAVETABLES_AT: usize = 0x8000;
const INSTRUMENTS_AT: usize = 0x10000;
pub const INSTRUMENT_BYTES: usize = 0x200;
const INSTRUMENT_NAME_AT: usize = 0x1F0;
const INSTRUMENT_NAME_BYTES: usize = 16;
const TRACKS_AT: usize = 0x20000;
const TRACK_HEADER_BYTES: usize = 8;
pub const TRACK_ROWS: usize = 64;
const TRACK_COLUMNS: usize = 5;
const TRACK_BYTES: usize = TRACK_HEADER_BYTES + TRACK_ROWS * TRACK_COLUMNS;
const TRACK_SPEED_BYTE: usize = 2;
const TRACK_LOOP_START_BYTE: usize = 3;
const TRACK_LOOP_END_BYTE: usize = 4;
const TRACK_HEADER_TAIL_AT: usize = 5;
const TRACK_HEADER_TAIL_BYTES: usize = TRACK_HEADER_BYTES - TRACK_HEADER_TAIL_AT;
const MUSIC_HEADER: [u8; 0x28] = [
    0x40, 0x00, 0x00, 0x02, 0x40, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x40, 0x00, 0x10, 0x00, 0x10, 0x00,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PicotronPattern {
    pub tracks: [u8; PATTERN_CHANNELS],
    pub flow: u8,
    pub channel_mask: u8,
    tail: [u8; PATTERN_BYTES - PATTERN_CHANNEL_MASK_BYTE - 1],
}

impl PicotronPattern {
    pub const LOOP_START: u8 = 0x1;
    pub const LOOP_BACK: u8 = 0x2;
    pub const STOP: u8 = 0x4;

    pub fn new(tracks: [u8; PATTERN_CHANNELS], flow: u8, channel_mask: u8) -> Self {
        Self {
            tracks,
            flow,
            channel_mask,
            tail: [0; PATTERN_BYTES - PATTERN_CHANNEL_MASK_BYTE - 1],
        }
    }

    fn read(bytes: &[u8]) -> Self {
        Self {
            tracks: std::array::from_fn(|channel| bytes[channel]),
            flow: bytes[PATTERN_FLOW_BYTE],
            channel_mask: bytes[PATTERN_CHANNEL_MASK_BYTE],
            tail: std::array::from_fn(|index| bytes[PATTERN_CHANNEL_MASK_BYTE + 1 + index]),
        }
    }

    fn write(&self, bytes: &mut [u8]) {
        bytes[..PATTERN_CHANNELS].copy_from_slice(&self.tracks);
        bytes[PATTERN_FLOW_BYTE] = self.flow;
        bytes[PATTERN_CHANNEL_MASK_BYTE] = self.channel_mask;
        bytes[PATTERN_CHANNEL_MASK_BYTE + 1..].copy_from_slice(&self.tail);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PicotronRow {
    pub pitch: u8,
    pub instrument: u8,
    pub volume: u8,
    pub effect: u8,
    pub parameter: u8,
}

impl PicotronRow {
    pub const EMPTY: u8 = 0xFF;
    pub const BLANK: Self = Self {
        pitch: Self::EMPTY,
        instrument: Self::EMPTY,
        volume: Self::EMPTY,
        effect: 0,
        parameter: 0,
    };
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PicotronTrack {
    pub row_count: u16,
    pub speed: u8,
    pub loop_start: u8,
    pub loop_end: u8,
    pub rows: [PicotronRow; TRACK_ROWS],
    header_tail: [u8; TRACK_HEADER_TAIL_BYTES],
}

impl PicotronTrack {
    pub fn new(speed: u8) -> Self {
        Self {
            row_count: TRACK_ROWS as u16,
            speed,
            loop_start: 0,
            loop_end: 0,
            rows: [PicotronRow::BLANK; TRACK_ROWS],
            header_tail: [0; TRACK_HEADER_TAIL_BYTES],
        }
    }

    pub fn played_length(&self) -> usize {
        match (self.loop_start, self.loop_end) {
            (start, 0) if start > 0 => usize::from(start).min(TRACK_ROWS),
            (start, end) if start < end => usize::from(end).min(TRACK_ROWS),
            _ => TRACK_ROWS,
        }
    }

    fn read(bytes: &[u8]) -> Self {
        let column =
            |column: usize, row: usize| bytes[TRACK_HEADER_BYTES + column * TRACK_ROWS + row];
        Self {
            row_count: u16::from_le_bytes([bytes[0], bytes[1]]),
            speed: bytes[TRACK_SPEED_BYTE],
            loop_start: bytes[TRACK_LOOP_START_BYTE],
            loop_end: bytes[TRACK_LOOP_END_BYTE],
            rows: std::array::from_fn(|row| PicotronRow {
                pitch: column(0, row),
                instrument: column(1, row),
                volume: column(2, row),
                effect: column(3, row),
                parameter: column(4, row),
            }),
            header_tail: std::array::from_fn(|index| bytes[TRACK_HEADER_TAIL_AT + index]),
        }
    }

    fn write(&self, bytes: &mut [u8]) {
        bytes[..2].copy_from_slice(&self.row_count.to_le_bytes());
        bytes[TRACK_SPEED_BYTE] = self.speed;
        bytes[TRACK_LOOP_START_BYTE] = self.loop_start;
        bytes[TRACK_LOOP_END_BYTE] = self.loop_end;
        bytes[TRACK_HEADER_TAIL_AT..TRACK_HEADER_BYTES].copy_from_slice(&self.header_tail);
        for (row, note) in self.rows.iter().enumerate() {
            let fields = [
                note.pitch,
                note.instrument,
                note.volume,
                note.effect,
                note.parameter,
            ];
            for (column, field) in fields.into_iter().enumerate() {
                bytes[TRACK_HEADER_BYTES + column * TRACK_ROWS + row] = field;
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PicotronInstrument {
    bytes: Vec<u8>,
}

impl PicotronInstrument {
    pub fn new(bytes: [u8; INSTRUMENT_BYTES]) -> Self {
        Self {
            bytes: bytes.to_vec(),
        }
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn name(&self) -> String {
        let field = &self.bytes[INSTRUMENT_NAME_AT..];
        let end = field
            .iter()
            .position(|&byte| byte == 0)
            .unwrap_or(field.len());
        String::from_utf8_lossy(&field[..end]).into_owned()
    }

    pub fn set_name(&mut self, name: &str) {
        let field = &mut self.bytes[INSTRUMENT_NAME_AT..];
        field.fill(0);
        let length = name.len().min(INSTRUMENT_NAME_BYTES);
        field[..length].copy_from_slice(&name.as_bytes()[..length]);
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MusicImage {
    bytes: Vec<u8>,
}

impl MusicImage {
    pub fn blank() -> Self {
        let mut bytes = vec![0; MUSIC_IMAGE_BYTES];
        bytes[..MUSIC_HEADER.len()].copy_from_slice(&MUSIC_HEADER);
        Self { bytes }
    }

    pub fn read(bytes: &[u8]) -> Result<Self, PicotronCartError> {
        if bytes.len() == MUSIC_IMAGE_BYTES {
            Ok(Self {
                bytes: bytes.to_vec(),
            })
        } else {
            Err(PicotronCartError::BadMusicImage)
        }
    }

    pub fn from_music_file(file: &[u8]) -> Result<Self, PicotronCartError> {
        let pod = Pod::read(file)?;
        Self::read(Userdata::read(pod.content())?.data())
    }

    pub fn to_music_file(&self, metadata: &str) -> Vec<u8> {
        let userdata = Userdata::bytes(self.bytes.clone()).write(PxuVariant::Mtf);
        Pod::new(metadata, userdata).write()
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn pattern(&self, index: usize) -> PicotronPattern {
        PicotronPattern::read(&self.bytes[pattern_range(index)])
    }

    pub fn set_pattern(&mut self, index: usize, pattern: PicotronPattern) {
        pattern.write(&mut self.bytes[pattern_range(index)]);
    }

    pub fn track(&self, index: usize) -> PicotronTrack {
        PicotronTrack::read(&self.bytes[track_range(index)])
    }

    pub fn set_track(&mut self, index: usize, track: &PicotronTrack) {
        track.write(&mut self.bytes[track_range(index)]);
    }

    pub fn instrument(&self, index: usize) -> PicotronInstrument {
        PicotronInstrument {
            bytes: self.bytes[instrument_range(index)].to_vec(),
        }
    }

    pub fn set_instrument(&mut self, index: usize, instrument: &PicotronInstrument) {
        self.bytes[instrument_range(index)].copy_from_slice(&instrument.bytes);
    }

    /// Writes wavetable samples, little-endian like Picotron's `poke2`, into the space
    /// between the patterns and the instruments.
    pub fn set_wavetable(&mut self, at: usize, samples: &[i16]) {
        let end = at + samples.len() * 2;
        assert!(WAVETABLES_AT <= at && end <= INSTRUMENTS_AT);
        for (bytes, sample) in self.bytes[at..end].chunks_mut(2).zip(samples) {
            bytes.copy_from_slice(&sample.to_le_bytes());
        }
    }
}

fn pattern_range(index: usize) -> std::ops::Range<usize> {
    let start = PATTERNS_AT + index * PATTERN_BYTES;
    assert!(start + PATTERN_BYTES <= WAVETABLES_AT);
    start..start + PATTERN_BYTES
}

fn instrument_range(index: usize) -> std::ops::Range<usize> {
    let start = INSTRUMENTS_AT + index * INSTRUMENT_BYTES;
    assert!(start + INSTRUMENT_BYTES <= TRACKS_AT);
    start..start + INSTRUMENT_BYTES
}

fn track_range(index: usize) -> std::ops::Range<usize> {
    let start = TRACKS_AT + index * TRACK_BYTES;
    start..start + TRACK_BYTES
}
