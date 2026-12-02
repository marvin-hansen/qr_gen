//! Output renderers: terminal (Unicode half blocks), SVG, and PNG — std only.

use crate::qr::QrCode;

/// Light modules around the symbol; the spec requires 4.
pub const QUIET_ZONE: isize = 4;

/// Render for a terminal using half-block characters (two module rows per text line).
/// Colours are forced to black-on-white so it scans on both dark and light themes.
pub fn to_terminal(qr: &QrCode) -> String {
    const START: &str = "\x1b[30;107m"; // black fg, bright white bg
    const RESET: &str = "\x1b[0m";
    let lo = -QUIET_ZONE;
    let hi = qr.size() as isize + QUIET_ZONE;
    let mut out = String::new();
    let mut y = lo;
    while y < hi {
        out.push_str(START);
        for x in lo..hi {
            let top = qr.get(x, y);
            let bottom = y + 1 < hi && qr.get(x, y + 1);
            out.push(match (top, bottom) {
                (true, true) => '█',
                (true, false) => '▀',
                (false, true) => '▄',
                (false, false) => ' ',
            });
        }
        out.push_str(RESET);
        out.push('\n');
        y += 2;
    }
    out
}

/// Render as a scalable SVG document (one path, 1 unit per module).
pub fn to_svg(qr: &QrCode) -> String {
    let dim = qr.size() as isize + 2 * QUIET_ZONE;
    let mut path = String::new();
    for y in 0..qr.size() as isize {
        for x in 0..qr.size() as isize {
            if qr.get(x, y) {
                path.push_str(&format!("M{},{}h1v1h-1z", x + QUIET_ZONE, y + QUIET_ZONE));
            }
        }
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <svg xmlns=\"http://www.w3.org/2000/svg\" version=\"1.1\" viewBox=\"0 0 {dim} {dim}\" \
         width=\"{px}\" height=\"{px}\" shape-rendering=\"crispEdges\">\n\
         <rect width=\"100%\" height=\"100%\" fill=\"#FFFFFF\"/>\n\
         <path d=\"{path}\" fill=\"#000000\"/>\n\
         </svg>\n",
        px = dim * 8,
    )
}

/// Render as a 1-bit grayscale PNG, `scale` pixels per module.
pub fn to_png(qr: &QrCode, scale: usize) -> Vec<u8> {
    let modules = qr.size() + 2 * QUIET_ZONE as usize;
    let width = modules * scale;
    let row_bytes = width.div_ceil(8);

    // Raw scanlines: filter byte 0 (None) + packed bits, 1 = white.
    let mut raw = Vec::with_capacity((row_bytes + 1) * width);
    for py in 0..width {
        raw.push(0);
        let my = (py / scale) as isize - QUIET_ZONE;
        let mut row = vec![0u8; row_bytes];
        for px in 0..width {
            let mx = (px / scale) as isize - QUIET_ZONE;
            if !qr.get(mx, my) {
                row[px / 8] |= 0x80 >> (px % 8);
            }
        }
        raw.extend_from_slice(&row);
    }

    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&(width as u32).to_be_bytes());
    ihdr.extend_from_slice(&(width as u32).to_be_bytes());
    ihdr.extend_from_slice(&[1, 0, 0, 0, 0]); // bit depth 1, grayscale, deflate, adaptive filter, no interlace

    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    write_chunk(&mut png, b"IHDR", &ihdr);
    write_chunk(&mut png, b"IDAT", &zlib_stored(&raw));
    write_chunk(&mut png, b"IEND", &[]);
    png
}

fn write_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let crc = crc32(&out[start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

/// Wrap data in a zlib stream using uncompressed ("stored") deflate blocks.
/// QR images are tiny and 1-bit, so skipping compression costs little.
fn zlib_stored(data: &[u8]) -> Vec<u8> {
    const MAX_BLOCK: usize = 65_535;
    let mut out = vec![0x78, 0x01]; // CMF/FLG: deflate, 32K window, no dict, check bits valid
    let mut chunks = data.chunks(MAX_BLOCK).peekable();
    if chunks.peek().is_none() {
        out.extend_from_slice(&[1, 0, 0, 0xFF, 0xFF]); // single empty final block
    }
    while let Some(chunk) = chunks.next() {
        let is_final = chunks.peek().is_none();
        let len = chunk.len() as u16;
        out.push(u8::from(is_final)); // BFINAL + BTYPE=00
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&(!len).to_le_bytes());
        out.extend_from_slice(chunk);
    }
    out.extend_from_slice(&adler32(data).to_be_bytes());
    out
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn adler32(data: &[u8]) -> u32 {
    const MOD: u32 = 65_521;
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in data {
        a = (a + byte as u32) % MOD;
        b = (b + a) % MOD;
    }
    (b << 16) | a
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checksums_known_values() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b"IEND"), 0xAE42_6082);
        assert_eq!(adler32(b"Wikipedia"), 0x11E6_0398);
    }

    #[test]
    fn zlib_splits_large_input() {
        let data = vec![7u8; 70_000];
        let z = zlib_stored(&data);
        // header + 2 block headers + data + adler
        assert_eq!(z.len(), 2 + 5 * 2 + 70_000 + 4);
        assert_eq!(z[2], 0); // first block not final
        assert_eq!(z[2 + 5 + 65_535], 1); // second block final
    }
}
