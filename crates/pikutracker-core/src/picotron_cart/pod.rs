use super::{PicotronCartError, lz4};

const METADATA_OPEN: &[u8] = b"--[[";
const METADATA_CLOSE: &[u8] = b"]]";
const LZ4_MARK: &[u8] = b"lz4\0";
const LENGTH_BYTES: usize = 4;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pod {
    metadata: String,
    content: Vec<u8>,
}

impl Pod {
    pub fn new(metadata: &str, content: Vec<u8>) -> Self {
        Self {
            metadata: metadata.to_owned(),
            content,
        }
    }

    pub fn read(file: &[u8]) -> Result<Self, PicotronCartError> {
        let inside = file
            .strip_prefix(METADATA_OPEN)
            .ok_or(PicotronCartError::BadPod)?;
        let close = inside
            .windows(METADATA_CLOSE.len())
            .position(|window| window == METADATA_CLOSE)
            .ok_or(PicotronCartError::BadPod)?;
        let metadata = String::from_utf8_lossy(&inside[..close]).into_owned();
        let rest = &inside[close + METADATA_CLOSE.len()..];
        let content = match rest.strip_prefix(LZ4_MARK) {
            Some(compressed) => read_lz4(compressed)?,
            None => rest.to_vec(),
        };
        Ok(Self { metadata, content })
    }

    pub fn write(&self) -> Vec<u8> {
        let block = lz4::compress(&self.content);
        [
            METADATA_OPEN,
            self.metadata.as_bytes(),
            METADATA_CLOSE,
            LZ4_MARK,
            &(block.len() as u32).to_le_bytes(),
            &(self.content.len() as u32).to_le_bytes(),
            &block,
        ]
        .concat()
    }

    pub fn metadata(&self) -> &str {
        &self.metadata
    }

    pub fn content(&self) -> &[u8] {
        &self.content
    }
}

fn read_lz4(compressed: &[u8]) -> Result<Vec<u8>, PicotronCartError> {
    let compressed_length = read_length(compressed, 0)?;
    let raw_length = read_length(compressed, LENGTH_BYTES)?;
    let block = compressed
        .get(2 * LENGTH_BYTES..2 * LENGTH_BYTES + compressed_length)
        .ok_or(PicotronCartError::BadLz4)?;
    lz4::decompress(block, raw_length)
}

fn read_length(bytes: &[u8], at: usize) -> Result<usize, PicotronCartError> {
    let field = bytes
        .get(at..at + LENGTH_BYTES)
        .ok_or(PicotronCartError::BadLz4)?;
    Ok(u32::from_le_bytes([field[0], field[1], field[2], field[3]]) as usize)
}
