use super::PicotronCartError;

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789_-";
const PADDING: u8 = b'=';
const BYTES_PER_GROUP: usize = 3;
const DIGITS_PER_GROUP: usize = 4;
const BITS_PER_DIGIT: usize = 6;
const DIGIT_MASK: u32 = 0x3F;

pub fn encode(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len().div_ceil(BYTES_PER_GROUP) * DIGITS_PER_GROUP);
    for group in bytes.chunks(BYTES_PER_GROUP) {
        let word = group.iter().enumerate().fold(0u32, |word, (index, &byte)| {
            word | u32::from(byte) << (16 - 8 * index)
        });
        let digits = group.len() + 1;
        for index in 0..DIGITS_PER_GROUP {
            if index < digits {
                let shift = (DIGITS_PER_GROUP - 1 - index) * BITS_PER_DIGIT;
                text.push(char::from(
                    ALPHABET[((word >> shift) & DIGIT_MASK) as usize],
                ));
            } else {
                text.push(char::from(PADDING));
            }
        }
    }
    text
}

pub fn decode(text: &str) -> Result<Vec<u8>, PicotronCartError> {
    let digits: Vec<u32> = text
        .bytes()
        .filter(|byte| !byte.is_ascii_whitespace() && *byte != PADDING)
        .map(digit_value)
        .collect::<Result<_, _>>()?;
    if digits.len() % DIGITS_PER_GROUP == 1 {
        return Err(PicotronCartError::BadBase64);
    }
    let mut bytes = Vec::with_capacity(digits.len() * BYTES_PER_GROUP / DIGITS_PER_GROUP);
    for group in digits.chunks(DIGITS_PER_GROUP) {
        let word = group
            .iter()
            .enumerate()
            .fold(0u32, |word, (index, &digit)| {
                word | digit << ((DIGITS_PER_GROUP - 1 - index) * BITS_PER_DIGIT)
            });
        for index in 0..group.len() - 1 {
            bytes.push((word >> (16 - 8 * index)) as u8);
        }
    }
    Ok(bytes)
}

fn digit_value(byte: u8) -> Result<u32, PicotronCartError> {
    ALPHABET
        .iter()
        .position(|&digit| digit == byte)
        .map(|position| position as u32)
        .ok_or(PicotronCartError::BadBase64)
}
