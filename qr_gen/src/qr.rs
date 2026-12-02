//! Minimal QR code encoder (ISO/IEC 18004), byte mode only, versions 1–40.
//!
//! Written against the standard library only, so the binary has no third-party
//! code in its supply chain.

use std::fmt;

/// Error-correction level. Higher levels survive more damage but hold less data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ecc {
    /// ~7% of codewords can be restored.
    Low,
    /// ~15% of codewords can be restored.
    Medium,
    /// ~25% of codewords can be restored.
    Quartile,
    /// ~30% of codewords can be restored.
    High,
}

impl Ecc {
    fn ordinal(self) -> usize {
        match self {
            Ecc::Low => 0,
            Ecc::Medium => 1,
            Ecc::Quartile => 2,
            Ecc::High => 3,
        }
    }

    /// The 2-bit value stored in the format information.
    fn format_bits(self) -> u32 {
        match self {
            Ecc::Low => 1,
            Ecc::Medium => 0,
            Ecc::Quartile => 3,
            Ecc::High => 2,
        }
    }

    pub fn letter(self) -> char {
        ['L', 'M', 'Q', 'H'][self.ordinal()]
    }
}

impl std::str::FromStr for Ecc {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_ascii_uppercase().as_str() {
            "L" | "LOW" => Ok(Ecc::Low),
            "M" | "MEDIUM" => Ok(Ecc::Medium),
            "Q" | "QUARTILE" => Ok(Ecc::Quartile),
            "H" | "HIGH" => Ok(Ecc::High),
            _ => Err(format!("invalid ECC level '{s}' (expected L, M, Q or H)")),
        }
    }
}

pub const MIN_VERSION: u8 = 1;
pub const MAX_VERSION: u8 = 40;

/// Reasons an input cannot be encoded.
#[derive(Debug, PartialEq, Eq)]
pub enum EncodeError {
    Empty,
    TooLong { len: usize, max: usize, ecc: Ecc },
}

impl fmt::Display for EncodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EncodeError::Empty => write!(f, "input is empty; nothing to encode"),
            EncodeError::TooLong { len, max, ecc } => {
                write!(
                    f,
                    "input is {len} bytes, but a QR code at ECC level {} holds at most {max} \
                     bytes (version 40). Shorten the input",
                    ecc.letter(),
                )?;
                if *ecc != Ecc::Low {
                    write!(
                        f,
                        " or pick a lower ECC level (L holds up to {})",
                        max_bytes(Ecc::Low)
                    )?;
                }
                write!(f, ".")
            }
        }
    }
}

impl std::error::Error for EncodeError {}

// Tables from ISO/IEC 18004 Table 9, indexed [ecc][version]; index 0 is unused.
const ECC_CODEWORDS_PER_BLOCK: [[u8; 41]; 4] = [
    [
        0, 7, 10, 15, 20, 26, 18, 20, 24, 30, 18, 20, 24, 26, 30, 22, 24, 28, 30, 28, 28, 28, 28,
        30, 30, 26, 28, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30,
    ],
    [
        0, 10, 16, 26, 18, 24, 16, 18, 22, 22, 26, 30, 22, 22, 24, 24, 28, 28, 26, 26, 26, 26, 28,
        28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28,
    ],
    [
        0, 13, 22, 18, 26, 18, 24, 18, 22, 20, 24, 28, 26, 24, 20, 30, 24, 28, 28, 26, 30, 28, 30,
        30, 30, 30, 28, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30,
    ],
    [
        0, 17, 28, 22, 16, 22, 28, 26, 26, 24, 28, 24, 28, 22, 24, 24, 30, 28, 28, 26, 28, 30, 24,
        30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30,
    ],
];

const NUM_ERROR_CORRECTION_BLOCKS: [[u8; 41]; 4] = [
    [
        0, 1, 1, 1, 1, 1, 2, 2, 2, 2, 4, 4, 4, 4, 4, 6, 6, 6, 6, 7, 8, 8, 9, 9, 10, 12, 12, 12, 13,
        14, 15, 16, 17, 18, 19, 19, 20, 21, 22, 24, 25,
    ],
    [
        0, 1, 1, 1, 2, 2, 4, 4, 4, 5, 5, 5, 8, 9, 9, 10, 10, 11, 13, 14, 16, 17, 17, 18, 20, 21,
        23, 25, 26, 28, 29, 31, 33, 35, 37, 38, 40, 43, 45, 47, 49,
    ],
    [
        0, 1, 1, 2, 2, 4, 4, 6, 6, 8, 8, 8, 10, 12, 16, 12, 17, 16, 18, 21, 20, 23, 23, 25, 27, 29,
        34, 34, 35, 38, 40, 43, 45, 48, 51, 53, 56, 59, 62, 65, 68,
    ],
    [
        0, 1, 1, 2, 4, 4, 4, 5, 6, 8, 8, 11, 11, 16, 16, 18, 16, 19, 21, 25, 25, 25, 34, 30, 32,
        35, 37, 40, 42, 45, 48, 51, 54, 57, 60, 63, 66, 70, 74, 77, 81,
    ],
];

/// Number of modules available for data + ECC codewords (excludes function patterns).
fn num_raw_data_modules(ver: u8) -> usize {
    let v = ver as usize;
    let mut result = (16 * v + 128) * v + 64;
    if v >= 2 {
        let num_align = v / 7 + 2;
        result -= (25 * num_align - 10) * num_align - 55;
        if v >= 7 {
            result -= 36;
        }
    }
    result
}

fn ecc_per_block(ver: u8, ecc: Ecc) -> usize {
    ECC_CODEWORDS_PER_BLOCK[ecc.ordinal()][ver as usize] as usize
}

fn num_blocks(ver: u8, ecc: Ecc) -> usize {
    NUM_ERROR_CORRECTION_BLOCKS[ecc.ordinal()][ver as usize] as usize
}

/// Number of 8-bit data codewords (payload, excluding ECC) for a version/level.
fn num_data_codewords(ver: u8, ecc: Ecc) -> usize {
    num_raw_data_modules(ver) / 8 - ecc_per_block(ver, ecc) * num_blocks(ver, ecc)
}

/// Width of the character-count field for byte mode.
fn char_count_bits(ver: u8) -> usize {
    if ver <= 9 { 8 } else { 16 }
}

/// Maximum number of payload bytes that fit in the given version at this level.
pub fn byte_capacity(ver: u8, ecc: Ecc) -> usize {
    let data_bits = num_data_codewords(ver, ecc) * 8;
    (data_bits - 4 - char_count_bits(ver)) / 8
}

/// Maximum number of payload bytes a QR code can hold at this level (version 40).
pub fn max_bytes(ecc: Ecc) -> usize {
    byte_capacity(MAX_VERSION, ecc)
}

/// Check that `data` can be encoded at `ecc` and return the smallest version that fits.
pub fn validate(data: &[u8], ecc: Ecc) -> Result<u8, EncodeError> {
    if data.is_empty() {
        return Err(EncodeError::Empty);
    }
    (MIN_VERSION..=MAX_VERSION)
        .find(|&v| data.len() <= byte_capacity(v, ecc))
        .ok_or(EncodeError::TooLong {
            len: data.len(),
            max: max_bytes(ecc),
            ecc,
        })
}

/// An encoded QR symbol: a square grid of dark (true) / light (false) modules.
pub struct QrCode {
    pub version: u8,
    pub ecc: Ecc,
    pub mask: u8,
    size: usize,
    modules: Vec<bool>,
    is_function: Vec<bool>,
}

impl QrCode {
    /// Encode raw bytes in byte mode at the smallest version that fits.
    pub fn encode(data: &[u8], ecc: Ecc) -> Result<Self, EncodeError> {
        let version = validate(data, ecc)?;
        let codewords = build_data_codewords(data, version, ecc);
        let all = add_ecc_and_interleave(&codewords, version, ecc);

        let size = version as usize * 4 + 17;
        let mut qr = QrCode {
            version,
            ecc,
            mask: 0,
            size,
            modules: vec![false; size * size],
            is_function: vec![false; size * size],
        };
        qr.draw_function_patterns();
        qr.draw_codewords(&all);

        // Try every mask and keep the one with the lowest penalty.
        let mut best = (u32::MAX, 0u8);
        for mask in 0..8 {
            qr.apply_mask(mask);
            qr.draw_format_bits(mask);
            let penalty = qr.penalty_score();
            if penalty < best.0 {
                best = (penalty, mask);
            }
            qr.apply_mask(mask); // XOR again to undo
        }
        qr.mask = best.1;
        qr.apply_mask(qr.mask);
        qr.draw_format_bits(qr.mask);
        qr.is_function = Vec::new(); // no longer needed
        Ok(qr)
    }

    /// Side length in modules (without quiet zone).
    pub fn size(&self) -> usize {
        self.size
    }

    /// Module colour at (x, y); coordinates outside the symbol are light.
    pub fn get(&self, x: isize, y: isize) -> bool {
        let n = self.size as isize;
        (0..n).contains(&x)
            && (0..n).contains(&y)
            && self.modules[y as usize * self.size + x as usize]
    }

    fn set_function(&mut self, x: usize, y: usize, dark: bool) {
        let i = y * self.size + x;
        self.modules[i] = dark;
        self.is_function[i] = true;
    }

    fn draw_function_patterns(&mut self) {
        let size = self.size;
        // Timing patterns.
        for i in 0..size {
            self.set_function(6, i, i % 2 == 0);
            self.set_function(i, 6, i % 2 == 0);
        }
        // Finder patterns (with separators).
        self.draw_finder(3, 3);
        self.draw_finder(size as isize - 4, 3);
        self.draw_finder(3, size as isize - 4);
        // Alignment patterns, skipping the three that overlap finders.
        let pos = alignment_positions(self.version);
        let n = pos.len();
        for i in 0..n {
            for j in 0..n {
                let overlaps_finder =
                    (i == 0 && j == 0) || (i == 0 && j == n - 1) || (i == n - 1 && j == 0);
                if !overlaps_finder {
                    self.draw_alignment(pos[i], pos[j]);
                }
            }
        }
        // Reserve format area (real bits are written after masking) and version info.
        self.draw_format_bits(0);
        self.draw_version();
    }

    fn draw_finder(&mut self, cx: isize, cy: isize) {
        for dy in -4..=4isize {
            for dx in -4..=4isize {
                let (x, y) = (cx + dx, cy + dy);
                if (0..self.size as isize).contains(&x) && (0..self.size as isize).contains(&y) {
                    let dist = dx.abs().max(dy.abs());
                    self.set_function(x as usize, y as usize, dist != 2 && dist != 4);
                }
            }
        }
    }

    fn draw_alignment(&mut self, cx: usize, cy: usize) {
        for dy in -2..=2isize {
            for dx in -2..=2isize {
                let x = (cx as isize + dx) as usize;
                let y = (cy as isize + dy) as usize;
                self.set_function(x, y, dx.abs().max(dy.abs()) != 1);
            }
        }
    }

    fn draw_format_bits(&mut self, mask: u8) {
        let data = (self.ecc.format_bits() << 3) | mask as u32;
        let mut rem = data;
        for _ in 0..10 {
            rem = (rem << 1) ^ ((rem >> 9) * 0x537);
        }
        let bits = ((data << 10) | rem) ^ 0x5412;
        let bit = |i: u32| (bits >> i) & 1 != 0;
        let size = self.size;

        // First copy, around the top-left finder.
        for i in 0..=5 {
            self.set_function(8, i as usize, bit(i));
        }
        self.set_function(8, 7, bit(6));
        self.set_function(8, 8, bit(7));
        self.set_function(7, 8, bit(8));
        for i in 9..15 {
            self.set_function(14 - i as usize, 8, bit(i));
        }
        // Second copy, split between the other two finders.
        for i in 0..8 {
            self.set_function(size - 1 - i as usize, 8, bit(i));
        }
        for i in 8..15 {
            self.set_function(8, size - 15 + i as usize, bit(i));
        }
        self.set_function(8, size - 8, true); // always-dark module
    }

    fn draw_version(&mut self) {
        if self.version < 7 {
            return;
        }
        let ver = self.version as u32;
        let mut rem = ver;
        for _ in 0..12 {
            rem = (rem << 1) ^ ((rem >> 11) * 0x1F25);
        }
        let bits = (ver << 12) | rem;
        for i in 0..18 {
            let dark = (bits >> i) & 1 != 0;
            let a = self.size - 11 + i % 3;
            let b = i / 3;
            self.set_function(a, b, dark);
            self.set_function(b, a, dark);
        }
    }

    /// Place codeword bits in the zig-zag pattern, skipping function modules.
    fn draw_codewords(&mut self, data: &[u8]) {
        let size = self.size;
        let total_bits = data.len() * 8;
        let mut i = 0;
        let mut right = size as isize - 1;
        while right >= 1 {
            if right == 6 {
                right = 5; // skip the vertical timing column
            }
            let upward = ((right + 1) & 2) == 0;
            for vert in 0..size {
                let y = if upward { size - 1 - vert } else { vert };
                for j in 0..2 {
                    let x = (right - j) as usize;
                    let idx = y * size + x;
                    if !self.is_function[idx] && i < total_bits {
                        self.modules[idx] = (data[i >> 3] >> (7 - (i & 7))) & 1 != 0;
                        i += 1;
                    }
                    // Remainder bits (if any) stay light, as initialised.
                }
            }
            right -= 2;
        }
        debug_assert_eq!(i, total_bits);
    }

    /// XOR the mask pattern onto all non-function modules. Applying twice undoes it.
    fn apply_mask(&mut self, mask: u8) {
        for y in 0..self.size {
            for x in 0..self.size {
                let invert = match mask {
                    0 => (x + y) % 2 == 0,
                    1 => y % 2 == 0,
                    2 => x % 3 == 0,
                    3 => (x + y) % 3 == 0,
                    4 => (x / 3 + y / 2) % 2 == 0,
                    5 => x * y % 2 + x * y % 3 == 0,
                    6 => (x * y % 2 + x * y % 3) % 2 == 0,
                    7 => ((x + y) % 2 + x * y % 3) % 2 == 0,
                    _ => unreachable!("mask must be 0..8"),
                };
                let i = y * self.size + x;
                if invert && !self.is_function[i] {
                    self.modules[i] = !self.modules[i];
                }
            }
        }
    }

    /// Mask evaluation penalty (ISO/IEC 18004 §7.8.3). Lower is better.
    fn penalty_score(&self) -> u32 {
        let n = self.size;
        let at = |x: usize, y: usize| self.modules[y * n + x];
        let mut score = 0u32;

        // N1 (runs of ≥5 same colour) and N3 (finder-like 1:1:3:1:1 with 4 light), rows and columns.
        const FINDER_A: [bool; 11] = [
            true, false, true, true, true, false, true, false, false, false, false,
        ];
        const FINDER_B: [bool; 11] = [
            false, false, false, false, true, false, true, true, true, false, true,
        ];
        for horizontal in [true, false] {
            for a in 0..n {
                let line: Vec<bool> = (0..n)
                    .map(|b| if horizontal { at(b, a) } else { at(a, b) })
                    .collect();
                let mut run = 1;
                for b in 1..=n {
                    if b < n && line[b] == line[b - 1] {
                        run += 1;
                    } else {
                        if run >= 5 {
                            score += 3 + (run - 5) as u32;
                        }
                        run = 1;
                    }
                }
                for w in line.windows(11) {
                    if w == FINDER_A || w == FINDER_B {
                        score += 40;
                    }
                }
            }
        }

        // N2: 2×2 blocks of one colour.
        for y in 0..n - 1 {
            for x in 0..n - 1 {
                let c = at(x, y);
                if c == at(x + 1, y) && c == at(x, y + 1) && c == at(x + 1, y + 1) {
                    score += 3;
                }
            }
        }

        // N4: dark/light balance, 10 points per 5% deviation from 50%.
        let dark = self.modules.iter().filter(|&&m| m).count();
        let total = n * n;
        let deviation = (dark * 20).abs_diff(total * 10); // = |dark/total - 0.5| * 20 * total
        score += (deviation / total) as u32 * 10;

        score
    }
}

fn alignment_positions(ver: u8) -> Vec<usize> {
    if ver == 1 {
        return Vec::new();
    }
    let v = ver as usize;
    let num_align = v / 7 + 2;
    let step = (v * 8 + num_align * 3 + 5) / (num_align * 4 - 4) * 2;
    let size = v * 4 + 17;
    let mut result = vec![6];
    result.extend((0..num_align - 1).rev().map(|i| size - 7 - i * step));
    result
}

/// Simple MSB-first bit writer.
struct BitBuffer {
    bytes: Vec<u8>,
    bit_len: usize,
}

impl BitBuffer {
    fn new() -> Self {
        BitBuffer {
            bytes: Vec::new(),
            bit_len: 0,
        }
    }

    fn push(&mut self, value: u32, len: usize) {
        debug_assert!(len <= 31 && value >> len == 0);
        for i in (0..len).rev() {
            if self.bit_len.is_multiple_of(8) {
                self.bytes.push(0);
            }
            if (value >> i) & 1 != 0 {
                *self.bytes.last_mut().unwrap() |= 0x80 >> (self.bit_len % 8);
            }
            self.bit_len += 1;
        }
    }
}

/// Mode indicator + count + data + terminator + padding, as data codewords.
fn build_data_codewords(data: &[u8], ver: u8, ecc: Ecc) -> Vec<u8> {
    let capacity_bits = num_data_codewords(ver, ecc) * 8;
    let mut bb = BitBuffer::new();
    bb.push(0b0100, 4); // byte mode
    bb.push(data.len() as u32, char_count_bits(ver));
    for &b in data {
        bb.push(b as u32, 8);
    }
    debug_assert!(bb.bit_len <= capacity_bits);

    let terminator = (capacity_bits - bb.bit_len).min(4);
    bb.push(0, terminator);
    let to_byte = (8 - bb.bit_len % 8) % 8;
    bb.push(0, to_byte);
    for pad in [0xEC, 0x11].iter().cycle() {
        if bb.bit_len >= capacity_bits {
            break;
        }
        bb.push(*pad, 8);
    }
    bb.bytes
}

/// Split data into blocks, append Reed–Solomon ECC to each, then interleave.
fn add_ecc_and_interleave(data: &[u8], ver: u8, ecc: Ecc) -> Vec<u8> {
    let blocks_n = num_blocks(ver, ecc);
    let ecc_len = ecc_per_block(ver, ecc);
    let raw_codewords = num_raw_data_modules(ver) / 8;
    let num_short = blocks_n - raw_codewords % blocks_n;
    let short_len = raw_codewords / blocks_n; // data + ecc length of a short block

    let divisor = rs_divisor(ecc_len);
    let mut blocks: Vec<Vec<u8>> = Vec::with_capacity(blocks_n);
    let mut k = 0;
    for i in 0..blocks_n {
        let data_len = short_len - ecc_len + usize::from(i >= num_short);
        let mut block = data[k..k + data_len].to_vec();
        k += data_len;
        let rem = rs_remainder(&block, &divisor);
        if i < num_short {
            block.push(0); // placeholder so all blocks have equal length; skipped below
        }
        block.extend(rem);
        blocks.push(block);
    }
    debug_assert_eq!(k, data.len());

    let mut result = Vec::with_capacity(raw_codewords);
    for i in 0..blocks[0].len() {
        for (j, block) in blocks.iter().enumerate() {
            if i != short_len - ecc_len || j >= num_short {
                result.push(block[i]);
            }
        }
    }
    debug_assert_eq!(result.len(), raw_codewords);
    result
}

/// Multiply in GF(2^8) with the QR polynomial x^8 + x^4 + x^3 + x^2 + 1.
fn gf_mul(x: u8, y: u8) -> u8 {
    let mut z: u16 = 0;
    for i in (0..8).rev() {
        z = (z << 1) ^ ((z >> 7) * 0x11D);
        z ^= ((y as u16 >> i) & 1) * x as u16;
    }
    z as u8
}

/// Generator polynomial coefficients (highest degree first, leading 1 omitted).
fn rs_divisor(degree: usize) -> Vec<u8> {
    let mut result = vec![0u8; degree];
    result[degree - 1] = 1;
    let mut root = 1u8;
    for _ in 0..degree {
        for j in 0..degree {
            result[j] = gf_mul(result[j], root);
            if j + 1 < degree {
                result[j] ^= result[j + 1];
            }
        }
        root = gf_mul(root, 0x02);
    }
    result
}

fn rs_remainder(data: &[u8], divisor: &[u8]) -> Vec<u8> {
    let mut result = vec![0u8; divisor.len()];
    for &b in data {
        let factor = b ^ result[0];
        result.remove(0);
        result.push(0);
        for (r, &d) in result.iter_mut().zip(divisor) {
            *r ^= gf_mul(d, factor);
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capacities_match_standard() {
        // Byte-mode capacities from ISO/IEC 18004 Table 7.
        let cases = [
            (1, [17, 14, 11, 7]),
            (2, [32, 26, 20, 14]),
            (5, [106, 84, 60, 44]),
            (10, [271, 213, 151, 119]),
            (40, [2953, 2331, 1663, 1273]),
        ];
        for (ver, caps) in cases {
            for (ecc, cap) in [Ecc::Low, Ecc::Medium, Ecc::Quartile, Ecc::High]
                .into_iter()
                .zip(caps)
            {
                assert_eq!(byte_capacity(ver, ecc), cap, "v{ver} {ecc:?}");
            }
        }
    }

    #[test]
    fn raw_module_counts() {
        // Total codewords per version (Table 1).
        assert_eq!(num_raw_data_modules(1) / 8, 26);
        assert_eq!(num_raw_data_modules(7) / 8, 196);
        assert_eq!(num_raw_data_modules(40) / 8, 3706);
    }

    #[test]
    fn rejects_empty_and_oversized() {
        assert_eq!(validate(b"", Ecc::Medium), Err(EncodeError::Empty));
        let max = max_bytes(Ecc::Medium);
        assert_eq!(validate(&vec![b'a'; max], Ecc::Medium), Ok(40));
        assert!(matches!(
            validate(&vec![b'a'; max + 1], Ecc::Medium),
            Err(EncodeError::TooLong { len, max: m, .. }) if len == max + 1 && m == max
        ));
    }

    #[test]
    fn picks_smallest_version() {
        assert_eq!(validate(&[b'a'; 14], Ecc::Medium), Ok(1));
        assert_eq!(validate(&[b'a'; 15], Ecc::Medium), Ok(2));
    }

    #[test]
    fn format_bits_known_value() {
        // ECC M, mask 0 → 101010000010010 (spec Annex C example).
        let data = Ecc::Medium.format_bits() << 3; // mask 0
        let mut rem = data;
        for _ in 0..10 {
            rem = (rem << 1) ^ ((rem >> 9) * 0x537);
        }
        assert_eq!(((data << 10) | rem) ^ 0x5412, 0b101010000010010);
    }

    #[test]
    fn version_7_info_bits() {
        // Version 7 info is 000111110010010100 (spec Annex D).
        let mut rem = 7u32;
        for _ in 0..12 {
            rem = (rem << 1) ^ ((rem >> 11) * 0x1F25);
        }
        assert_eq!((7 << 12) | rem, 0b000111110010010100);
    }

    #[test]
    fn alignment_pattern_positions() {
        assert_eq!(alignment_positions(2), vec![6, 18]);
        assert_eq!(alignment_positions(7), vec![6, 22, 38]);
        assert_eq!(alignment_positions(32), vec![6, 34, 60, 86, 112, 138]);
        assert_eq!(alignment_positions(40), vec![6, 30, 58, 86, 114, 142, 170]);
    }

    #[test]
    fn reed_solomon_known_vector() {
        // "01234567" numeric, version 1-M, from the spec's worked example (Annex I).
        let data = [
            0x10, 0x20, 0x0C, 0x56, 0x61, 0x80, 0xEC, 0x11, 0xEC, 0x11, 0xEC, 0x11, 0xEC, 0x11,
            0xEC, 0x11,
        ];
        let ecc = rs_remainder(&data, &rs_divisor(10));
        assert_eq!(
            ecc,
            [0xA5, 0x24, 0xD4, 0xC1, 0xED, 0x36, 0xC7, 0x87, 0x2C, 0x55]
        );
    }

    #[test]
    fn encode_all_versions_and_levels() {
        for ecc in [Ecc::Low, Ecc::Medium, Ecc::Quartile, Ecc::High] {
            for ver in 1..=40 {
                let data = vec![b'x'; byte_capacity(ver, ecc)];
                let qr = QrCode::encode(&data, ecc).unwrap();
                assert_eq!(qr.version, ver);
                assert_eq!(qr.size(), ver as usize * 4 + 17);
            }
        }
    }
}
