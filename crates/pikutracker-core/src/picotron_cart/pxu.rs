use super::PicotronCartError;

const MAGIC: &[u8] = b"pxu\0";
const U8_TYPE: u8 = 3;
const TYPE_MASK: u8 = 0x3F;
const DIMENSION_SHIFT: u32 = 6;
const COMPRESSION_SHIFT: u32 = 4;
const RAW_COMPRESSION: u8 = 1;
const MTF_COMPRESSION: u8 = 2;
const WIDE_SIZES: u8 = 0x08;
const WIDE_SIZE_BYTES: usize = 4;
const MTF_INDEX_BITS: u8 = 4;
const MTF_INDEX_BITS_MAX: u8 = 6;
const COUNT_BYTE_MAX: usize = 255;
const VALUES: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PxuVariant {
    Raw,
    Mtf,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Userdata {
    variant: PxuVariant,
    dimensions: Vec<u32>,
    data: Vec<u8>,
}

impl Userdata {
    pub fn bytes(data: Vec<u8>) -> Self {
        Self {
            variant: PxuVariant::Mtf,
            dimensions: vec![data.len() as u32],
            data,
        }
    }

    pub fn read(bytes: &[u8]) -> Result<Self, PicotronCartError> {
        let mut reader = Reader {
            bytes: bytes.strip_prefix(MAGIC).ok_or(PicotronCartError::BadPxu)?,
            at: 0,
        };
        let format = reader.byte()?;
        let flags = reader.byte()?;
        if format & TYPE_MASK != U8_TYPE {
            return Err(PicotronCartError::BadPxu);
        }
        let variant = match flags >> COMPRESSION_SHIFT {
            RAW_COMPRESSION => PxuVariant::Raw,
            MTF_COMPRESSION => PxuVariant::Mtf,
            _ => return Err(PicotronCartError::BadPxu),
        };
        let dimension_count = usize::from(format >> DIMENSION_SHIFT) + 1;
        let dimensions = (0..dimension_count)
            .map(|_| reader.size(flags & WIDE_SIZES != 0))
            .collect::<Result<Vec<u32>, _>>()?;
        let length = dimensions.iter().map(|&size| size as usize).product();
        let data = match variant {
            PxuVariant::Raw => reader.take(length)?.to_vec(),
            PxuVariant::Mtf => read_mtf(&mut reader, length)?,
        };
        Ok(Self {
            variant,
            dimensions,
            data,
        })
    }

    pub fn write(&self, variant: PxuVariant) -> Vec<u8> {
        let wide = self
            .dimensions
            .iter()
            .any(|&size| size > u32::from(u8::MAX));
        let compression = match variant {
            PxuVariant::Raw => RAW_COMPRESSION,
            PxuVariant::Mtf => MTF_COMPRESSION,
        };
        let mut bytes = MAGIC.to_vec();
        bytes.push(((self.dimensions.len() as u8 - 1) << DIMENSION_SHIFT) | U8_TYPE);
        bytes.push(compression << COMPRESSION_SHIFT | if wide { WIDE_SIZES } else { 0 });
        for &size in &self.dimensions {
            if wide {
                bytes.extend_from_slice(&size.to_le_bytes());
            } else {
                bytes.push(size as u8);
            }
        }
        match variant {
            PxuVariant::Raw => bytes.extend_from_slice(&self.data),
            PxuVariant::Mtf => write_mtf(&mut bytes, &self.data),
        }
        bytes
    }

    pub fn variant(&self) -> PxuVariant {
        self.variant
    }

    pub fn dimensions(&self) -> &[u32] {
        &self.dimensions
    }

    pub fn data(&self) -> &[u8] {
        &self.data
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn byte(&mut self) -> Result<u8, PicotronCartError> {
        Ok(self.take(1)?[0])
    }

    fn take(&mut self, length: usize) -> Result<&'a [u8], PicotronCartError> {
        let taken = self
            .bytes
            .get(self.at..self.at + length)
            .ok_or(PicotronCartError::BadPxu)?;
        self.at += length;
        Ok(taken)
    }

    fn size(&mut self, wide: bool) -> Result<u32, PicotronCartError> {
        if wide {
            let field = self.take(WIDE_SIZE_BYTES)?;
            Ok(u32::from_le_bytes([field[0], field[1], field[2], field[3]]))
        } else {
            Ok(u32::from(self.byte()?))
        }
    }

    fn extended_count(&mut self) -> Result<usize, PicotronCartError> {
        let mut count = 0;
        loop {
            let byte = usize::from(self.byte()?);
            count += byte;
            if byte != COUNT_BYTE_MAX {
                return Ok(count);
            }
        }
    }
}

struct MoveToFront {
    values: [u8; VALUES],
    recent_slots: Vec<usize>,
    literal_index: usize,
}

impl MoveToFront {
    fn new(index_bits: u8) -> Self {
        Self {
            values: std::array::from_fn(|value| value as u8),
            recent_slots: (0..VALUES).collect(),
            literal_index: (1 << index_bits) - 1,
        }
    }

    fn slot_of(&self, value: u8) -> Option<usize> {
        self.values[..self.literal_index]
            .iter()
            .position(|&held| held == value)
    }

    fn use_slot(&mut self, slot: usize) -> u8 {
        let position = self
            .recent_slots
            .iter()
            .position(|&recent| recent == slot)
            .unwrap_or(0);
        let used = self.recent_slots.remove(position);
        self.recent_slots.insert(0, used);
        self.values[slot]
    }

    fn take_literal(&mut self, value: u8) {
        self.values[self.recent_slots[self.literal_index - 1]] = value;
    }
}

fn read_mtf(reader: &mut Reader, length: usize) -> Result<Vec<u8>, PicotronCartError> {
    let index_bits = reader.byte()?;
    if !(1..=MTF_INDEX_BITS_MAX).contains(&index_bits) {
        return Err(PicotronCartError::BadPxu);
    }
    let count_limit = 1usize << (8 - index_bits);
    let mut table = MoveToFront::new(index_bits);
    let mut data = Vec::with_capacity(length);
    while data.len() < length {
        let code = reader.byte()?;
        let index = usize::from(code) & table.literal_index;
        let mut count = usize::from(code >> index_bits) + 1;
        let value = if index == table.literal_index {
            let value = reader.byte()?;
            table.take_literal(value);
            value
        } else {
            table.use_slot(index)
        };
        if count == count_limit {
            count += reader.extended_count()?;
        }
        if data.len() + count > length {
            return Err(PicotronCartError::BadPxu);
        }
        data.resize(data.len() + count, value);
    }
    Ok(data)
}

fn write_mtf(bytes: &mut Vec<u8>, data: &[u8]) {
    bytes.push(MTF_INDEX_BITS);
    let count_limit = 1usize << (8 - MTF_INDEX_BITS);
    let mut table = MoveToFront::new(MTF_INDEX_BITS);
    let mut at = 0;
    while at < data.len() {
        let value = data[at];
        let count = data[at..].iter().take_while(|&&next| next == value).count();
        let code_count = (count.min(count_limit) - 1) as u8;
        match table.slot_of(value) {
            Some(slot) => {
                bytes.push(code_count << MTF_INDEX_BITS | slot as u8);
                table.use_slot(slot);
            }
            None => {
                bytes.push(code_count << MTF_INDEX_BITS | table.literal_index as u8);
                bytes.push(value);
                table.take_literal(value);
            }
        }
        if count >= count_limit {
            let mut rest = count - count_limit;
            while rest >= COUNT_BYTE_MAX {
                bytes.push(COUNT_BYTE_MAX as u8);
                rest -= COUNT_BYTE_MAX;
            }
            bytes.push(rest as u8);
        }
        at += count;
    }
}
