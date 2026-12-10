pub mod base64;
pub mod lz4;
mod music;
mod pod;
mod pxu;

pub use music::{
    ENVELOPES_AT, INSTRUMENT_BYTES, MUSIC_IMAGE_BYTES, MusicImage, NODE_BYTES, PATTERN_CHANNELS,
    PicotronEnvelope, PicotronInstrument, PicotronKnob, PicotronParameter, PicotronPattern,
    PicotronRow, PicotronTrack, TRACK_ROWS, WAVETABLES_AT,
};
pub use pod::Pod;
pub use pxu::{PxuVariant, Userdata};

use sha1::{Digest, Sha1};
use std::fmt;

const HEADER: &[u8] = b"picotron cartridge";
const NEW_CART_PREAMBLE: &[u8] = b"picotron cartridge // www.picotron.net\nversion 2\n\n";
const NEW_CART_FOLDERS: [&str; 3] = ["gfx/", "map/", "sfx/"];
const NEW_CART_MAIN_PATH: &str = "main.lua";
const NEW_CART_MAIN_BODY: &[u8] = b"--[[pod_format=\"raw\"]]\n\n";
const SECTION_MARK: &[u8] = b":: ";
const END_PATH: &[u8] = b"[eoc]";
const BINARY_MARK: &[u8] = b"b64$";
const LINE_WIDTH: usize = 76;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PicotronCartError {
    NotAPicotronCart,
    BadBase64,
    BadPod,
    BadLz4,
    BadPxu,
    BadMusicImage,
}

impl fmt::Display for PicotronCartError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAPicotronCart => write!(formatter, "NOT A PICOTRON CART"),
            Self::BadBase64 => write!(formatter, "A BINARY FILE IS DAMAGED"),
            Self::BadPod => write!(formatter, "A POD FILE IS DAMAGED"),
            Self::BadLz4 => write!(formatter, "A COMPRESSED FILE IS DAMAGED"),
            Self::BadPxu => write!(formatter, "A USERDATA FILE IS DAMAGED"),
            Self::BadMusicImage => write!(formatter, "A MUSIC FILE IS NOT 256 KIB"),
        }
    }
}

impl std::error::Error for PicotronCartError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Section {
    path: String,
    body: Vec<u8>,
}

impl Section {
    pub fn binary(path: &str, file: &[u8]) -> Self {
        let text = [BINARY_MARK, base64::encode(file).as_bytes()].concat();
        let mut body = Vec::with_capacity(text.len() + text.len() / LINE_WIDTH + 1);
        for line in text.chunks(LINE_WIDTH) {
            body.extend_from_slice(line);
            body.push(b'\n');
        }
        Self {
            path: path.to_owned(),
            body,
        }
    }

    pub fn path(&self) -> &str {
        &self.path
    }

    pub fn hash(&self) -> String {
        Sha1::digest(&self.body)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    pub fn is_binary(&self) -> bool {
        self.body.starts_with(BINARY_MARK)
    }

    pub fn file(&self) -> Result<Vec<u8>, PicotronCartError> {
        match self.body.strip_prefix(BINARY_MARK) {
            Some(digits) => base64::decode(&String::from_utf8_lossy(digits)),
            None => Ok(self.body.strip_suffix(b"\n").unwrap_or(&self.body).to_vec()),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PicotronCart {
    preamble: Vec<u8>,
    sections: Vec<Section>,
    ending: Vec<u8>,
}

impl PicotronCart {
    pub fn new_cart_bytes() -> Vec<u8> {
        let cart = Self {
            preamble: NEW_CART_PREAMBLE.to_vec(),
            sections: NEW_CART_FOLDERS
                .iter()
                .map(|folder| Section {
                    path: (*folder).to_owned(),
                    body: Vec::new(),
                })
                .chain(std::iter::once(Section {
                    path: NEW_CART_MAIN_PATH.to_owned(),
                    body: NEW_CART_MAIN_BODY.to_vec(),
                }))
                .collect(),
            ending: [SECTION_MARK, END_PATH, b"\n"].concat(),
        };
        cart.write()
    }

    pub fn read(bytes: &[u8]) -> Result<Self, PicotronCartError> {
        if !bytes.starts_with(HEADER) {
            return Err(PicotronCartError::NotAPicotronCart);
        }
        let lines = line_starts(bytes);
        let mut marks = lines
            .iter()
            .copied()
            .filter(|&start| bytes[start..].starts_with(SECTION_MARK));
        let first = marks.next().unwrap_or(bytes.len());
        let mut cart = Self {
            preamble: bytes[..first].to_vec(),
            sections: Vec::new(),
            ending: Vec::new(),
        };
        let mut start = first;
        while start < bytes.len() {
            let header_end = line_end(bytes, start);
            let path = &bytes[start + SECTION_MARK.len()..header_end];
            if path == END_PATH {
                cart.ending = bytes[start..].to_vec();
                break;
            }
            let next = marks.next().unwrap_or(bytes.len());
            let body_start = (header_end + 1).min(next);
            cart.sections.push(Section {
                path: String::from_utf8_lossy(path).into_owned(),
                body: bytes[body_start..next].to_vec(),
            });
            start = next;
        }
        Ok(cart)
    }

    pub fn write(&self) -> Vec<u8> {
        let mut bytes = self.preamble.clone();
        for section in &self.sections {
            bytes.extend_from_slice(SECTION_MARK);
            bytes.extend_from_slice(section.path.as_bytes());
            bytes.push(b'\n');
            bytes.extend_from_slice(&section.body);
        }
        bytes.extend_from_slice(&self.ending);
        bytes
    }

    pub fn sections(&self) -> &[Section] {
        &self.sections
    }

    pub fn section(&self, path: &str) -> Option<&Section> {
        self.sections.iter().find(|section| section.path == path)
    }

    pub fn set_section(&mut self, section: Section) {
        match self
            .sections
            .iter_mut()
            .find(|held| held.path == section.path)
        {
            Some(held) => *held = section,
            None => self.sections.push(section),
        }
    }

    pub fn remove_section(&mut self, path: &str) {
        self.sections.retain(|section| section.path != path);
    }
}

fn line_starts(bytes: &[u8]) -> Vec<usize> {
    std::iter::once(0)
        .chain(
            bytes
                .iter()
                .enumerate()
                .filter(|&(_, &byte)| byte == b'\n')
                .map(|(index, _)| index + 1),
        )
        .filter(|&start| start < bytes.len())
        .collect()
}

fn line_end(bytes: &[u8], start: usize) -> usize {
    bytes[start..]
        .iter()
        .position(|&byte| byte == b'\n')
        .map_or(bytes.len(), |offset| start + offset)
}
