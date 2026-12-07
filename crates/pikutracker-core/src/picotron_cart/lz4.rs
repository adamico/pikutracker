use super::PicotronCartError;

const MIN_MATCH: usize = 4;
const MATCH_FIND_LIMIT: usize = 12;
const LAST_LITERALS: usize = 5;
const MIN_INPUT: usize = MATCH_FIND_LIMIT + 1;
const LENGTH_BITS: u32 = 4;
const LENGTH_MASK: usize = 15;
const OPTIMAL_MATCH: isize = (LENGTH_MASK as isize - 1) + MIN_MATCH as isize;
const DISTANCE_MAX: u32 = 65_535;
const HASH_LOG: u32 = 15;
const HASH_MULTIPLIER: u32 = 2_654_435_761;
const CHAIN_SIZE: usize = 1 << 16;
const SEARCH_ATTEMPTS: u32 = 2;
const INDEX_BASE: u32 = 1 << 16;
const LENGTH_BYTE_MAX: usize = 255;

pub fn decompress(block: &[u8], length: usize) -> Result<Vec<u8>, PicotronCartError> {
    let mut out = Vec::with_capacity(length);
    let mut at = 0;
    while at < block.len() {
        let token = block[at];
        at += 1;
        let literals = read_length(block, &mut at, usize::from(token >> LENGTH_BITS))?;
        let end = at.checked_add(literals).filter(|&end| end <= block.len());
        let end = end.ok_or(PicotronCartError::BadLz4)?;
        out.extend_from_slice(&block[at..end]);
        at = end;
        if at == block.len() {
            break;
        }
        let offset = usize::from(u16::from_le_bytes([
            block[at],
            *block.get(at + 1).ok_or(PicotronCartError::BadLz4)?,
        ]));
        at += 2;
        let matched = read_length(block, &mut at, usize::from(token) & LENGTH_MASK)? + MIN_MATCH;
        if offset == 0 || offset > out.len() {
            return Err(PicotronCartError::BadLz4);
        }
        let from = out.len() - offset;
        for index in 0..matched {
            out.push(out[from + index]);
        }
    }
    if out.len() == length {
        Ok(out)
    } else {
        Err(PicotronCartError::BadLz4)
    }
}

fn read_length(block: &[u8], at: &mut usize, nibble: usize) -> Result<usize, PicotronCartError> {
    let mut length = nibble;
    if nibble == LENGTH_MASK {
        loop {
            let byte = *block.get(*at).ok_or(PicotronCartError::BadLz4)?;
            *at += 1;
            length += usize::from(byte);
            if usize::from(byte) != LENGTH_BYTE_MAX {
                break;
            }
        }
    }
    Ok(length)
}

pub fn compress(input: &[u8]) -> Vec<u8> {
    HashChain::new(input).compress()
}

#[derive(Clone, Copy)]
struct Found {
    length: isize,
    matched: isize,
    start: isize,
}

struct HashChain<'a> {
    input: &'a [u8],
    hash_table: Vec<u32>,
    chain_table: Vec<u16>,
    next_to_update: u32,
    out: Vec<u8>,
    anchor: isize,
}

impl<'a> HashChain<'a> {
    fn new(input: &'a [u8]) -> Self {
        Self {
            input,
            hash_table: vec![0; 1 << HASH_LOG],
            chain_table: vec![u16::MAX; CHAIN_SIZE],
            next_to_update: INDEX_BASE,
            out: Vec::with_capacity(input.len() / 2 + 16),
            anchor: 0,
        }
    }

    fn compress(mut self) -> Vec<u8> {
        if self.input.len() >= MIN_INPUT {
            self.compress_sequences();
        }
        self.write_last_literals();
        self.out
    }

    fn compress_sequences(&mut self) {
        let match_find_limit = (self.input.len() - MATCH_FIND_LIMIT) as isize;
        let match_limit = (self.input.len() - LAST_LITERALS) as isize;
        let mut ip: isize = 0;
        'sequences: while ip <= match_find_limit {
            let first = self.wider_match(ip, ip, match_limit, MIN_MATCH as isize - 1);
            let Some(first) = first else {
                ip += 1;
                continue;
            };
            let mut ml = first.length;
            let mut reference = first.matched;
            let (mut start0, mut ref0, mut ml0) = (ip, reference, ml);
            let mut second;
            let mut third;
            'search2: loop {
                let found = if ip + ml <= match_find_limit {
                    self.wider_match(ip + ml - 2, ip, match_limit, ml)
                } else {
                    None
                };
                let Some(found) = found else {
                    self.encode(&mut ip, ml, reference);
                    continue 'sequences;
                };
                second = found;
                if start0 < ip && second.start < ip + ml0 {
                    ip = start0;
                    reference = ref0;
                    ml = ml0;
                }
                if second.start - ip < 3 {
                    ml = second.length;
                    ip = second.start;
                    reference = second.matched;
                    continue 'search2;
                }
                loop {
                    if second.start - ip < OPTIMAL_MATCH {
                        let mut new_ml = ml.min(OPTIMAL_MATCH);
                        if ip + new_ml > second.start + second.length - MIN_MATCH as isize {
                            new_ml = second.start - ip + second.length - MIN_MATCH as isize;
                        }
                        let correction = new_ml - (second.start - ip);
                        shift(&mut second, correction);
                    }
                    let found = if second.start + second.length <= match_find_limit {
                        self.wider_match(
                            second.start + second.length - 3,
                            second.start,
                            match_limit,
                            second.length,
                        )
                    } else {
                        None
                    };
                    let Some(found) = found else {
                        if second.start < ip + ml {
                            ml = second.start - ip;
                        }
                        self.encode(&mut ip, ml, reference);
                        ip = second.start;
                        self.encode(&mut ip, second.length, second.matched);
                        continue 'sequences;
                    };
                    third = found;
                    if third.start < ip + ml + 3 {
                        if third.start >= ip + ml {
                            if second.start < ip + ml {
                                let correction = ip + ml - second.start;
                                shift(&mut second, correction);
                                if second.length < MIN_MATCH as isize {
                                    second = third;
                                }
                            }
                            self.encode(&mut ip, ml, reference);
                            ip = third.start;
                            reference = third.matched;
                            ml = third.length;
                            (start0, ref0, ml0) = (second.start, second.matched, second.length);
                            continue 'search2;
                        }
                        second = third;
                        continue;
                    }
                    if second.start < ip + ml {
                        if second.start - ip < OPTIMAL_MATCH {
                            ml = ml.min(OPTIMAL_MATCH);
                            if ip + ml > second.start + second.length - MIN_MATCH as isize {
                                ml = second.start - ip + second.length - MIN_MATCH as isize;
                            }
                            let correction = ml - (second.start - ip);
                            shift(&mut second, correction);
                        } else {
                            ml = second.start - ip;
                        }
                    }
                    self.encode(&mut ip, ml, reference);
                    ip = second.start;
                    reference = second.matched;
                    ml = second.length;
                    second = third;
                }
            }
        }
    }

    fn wider_match(
        &mut self,
        ip: isize,
        low_limit: isize,
        high_limit: isize,
        longest: isize,
    ) -> Option<Found> {
        let input = self.input;
        let ip_index = ip as u32 + INDEX_BASE;
        let lowest_index = if INDEX_BASE + DISTANCE_MAX + 1 > ip_index {
            INDEX_BASE
        } else {
            ip_index - DISTANCE_MAX
        };
        let look_back = ip - low_limit;
        let pattern = read32(input, ip);
        self.insert(ip_index);
        let mut match_index = i64::from(self.hash_table[hash(pattern)]);
        let mut attempts = SEARCH_ATTEMPTS;
        let mut best = Found {
            length: longest,
            matched: 0,
            start: 0,
        };
        let mut improved = false;
        while match_index >= i64::from(lowest_index) && attempts > 0 {
            attempts -= 1;
            let matched = (match_index - i64::from(INDEX_BASE)) as isize;
            if read16(input, low_limit + best.length - 1)
                == read16(input, matched - look_back + best.length - 1)
                && read32(input, matched) == pattern
            {
                let back = if look_back > 0 {
                    count_back(input, ip, matched, low_limit)
                } else {
                    0
                };
                let length = MIN_MATCH as isize
                    + count(
                        input,
                        ip + MIN_MATCH as isize,
                        matched + MIN_MATCH as isize,
                        high_limit,
                    )
                    - back;
                if length > best.length {
                    best = Found {
                        length,
                        matched: matched + back,
                        start: ip + back,
                    };
                    improved = true;
                }
            }
            match_index -= i64::from(self.chain_table[match_index as usize % CHAIN_SIZE]);
        }
        improved.then_some(best)
    }

    fn insert(&mut self, target: u32) {
        while self.next_to_update < target {
            let index = self.next_to_update;
            let position = (index - INDEX_BASE) as isize;
            let slot = hash(read32(self.input, position));
            let delta = (index - self.hash_table[slot]).min(DISTANCE_MAX);
            self.chain_table[index as usize % CHAIN_SIZE] = delta as u16;
            self.hash_table[slot] = index;
            self.next_to_update += 1;
        }
    }

    fn encode(&mut self, ip: &mut isize, length: isize, reference: isize) {
        let literals = (*ip - self.anchor) as usize;
        let token_at = self.out.len();
        self.out.push(0);
        let literal_nibble = write_length(&mut self.out, literals);
        let anchor = self.anchor as usize;
        self.out
            .extend_from_slice(&self.input[anchor..anchor + literals]);
        self.out
            .extend_from_slice(&((*ip - reference) as u16).to_le_bytes());
        let match_nibble = write_length(&mut self.out, length as usize - MIN_MATCH);
        self.out[token_at] = literal_nibble << LENGTH_BITS | match_nibble;
        *ip += length;
        self.anchor = *ip;
    }

    fn write_last_literals(&mut self) {
        let anchor = self.anchor as usize;
        let literals = self.input.len() - anchor;
        let token_at = self.out.len();
        self.out.push(0);
        let nibble = write_length(&mut self.out, literals);
        self.out[token_at] = nibble << LENGTH_BITS;
        self.out.extend_from_slice(&self.input[anchor..]);
    }
}

fn shift(found: &mut Found, correction: isize) {
    if correction > 0 {
        found.start += correction;
        found.matched += correction;
        found.length -= correction;
    }
}

fn write_length(out: &mut Vec<u8>, length: usize) -> u8 {
    if length < LENGTH_MASK {
        return length as u8;
    }
    let mut rest = length - LENGTH_MASK;
    while rest >= LENGTH_BYTE_MAX {
        out.push(LENGTH_BYTE_MAX as u8);
        rest -= LENGTH_BYTE_MAX;
    }
    out.push(rest as u8);
    LENGTH_MASK as u8
}

fn hash(sequence: u32) -> usize {
    (sequence.wrapping_mul(HASH_MULTIPLIER) >> (32 - HASH_LOG)) as usize
}

fn read32(input: &[u8], at: isize) -> u32 {
    let at = at as usize;
    u32::from_le_bytes([input[at], input[at + 1], input[at + 2], input[at + 3]])
}

fn read16(input: &[u8], at: isize) -> u16 {
    let at = at as usize;
    u16::from_le_bytes([input[at], input[at + 1]])
}

fn count(input: &[u8], from: isize, matched: isize, limit: isize) -> isize {
    let mut length = 0;
    while from + length < limit
        && input[(from + length) as usize] == input[(matched + length) as usize]
    {
        length += 1;
    }
    length
}

fn count_back(input: &[u8], ip: isize, matched: isize, low_limit: isize) -> isize {
    let min = (low_limit - ip).max(-matched);
    let mut back = 0;
    while back > min && input[(ip + back - 1) as usize] == input[(matched + back - 1) as usize] {
        back -= 1;
    }
    back
}
