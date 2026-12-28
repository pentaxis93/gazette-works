//! The check a captured PNG passes before Gazette keeps it as a figure.

use std::io::Cursor;

pub const MAX_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_DECODED: u64 = 64 * 1024 * 1024;
pub const MAX_DIMENSION: u32 = 10_000;
const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
const ADAM7: [(u64, u64, u64, u64); 7] = [
    (0, 0, 8, 8),
    (4, 0, 8, 8),
    (0, 4, 4, 8),
    (2, 0, 4, 4),
    (0, 2, 2, 4),
    (1, 0, 2, 2),
    (0, 1, 1, 2),
];

/// Reads the file twice, since decoding alone lets two faults through: the
/// `png` crate skips the CRC of a chunk it does not interpret, and leaves a
/// pixel's palette index unchecked. [`walk`] and [`decode`] cover them.
pub fn check(bytes: &[u8]) -> Result<(), String> {
    if bytes.len() > MAX_BYTES {
        return Err("the PNG is larger than 64 MiB".into());
    }
    if !bytes.starts_with(SIGNATURE) {
        return Err("the file is not a PNG".into());
    }
    let header = walk(bytes)?;
    header.check()?;
    if header.decoded_size() > MAX_DECODED {
        return Err("the PNG would decode to more than 64 MiB".into());
    }
    decode(bytes)
}

struct Header {
    width: u32,
    height: u32,
    bit_depth: u8,
    color_type: u8,
    interlaced: bool,
}

/// Walks the chunk lengths from the signature to `IEND`, verifying each CRC.
fn walk(bytes: &[u8]) -> Result<Header, String> {
    let mut offset = SIGNATURE.len();
    let mut header: Option<Header> = None;
    loop {
        let rest = &bytes[offset..];
        if rest.len() < 12 {
            return Err("the PNG ends inside a chunk".into());
        }
        let length = usize::try_from(u32::from_be_bytes([rest[0], rest[1], rest[2], rest[3]]))
            .map_err(|_| "the PNG has an oversized chunk".to_string())?;
        let end = length
            .checked_add(12)
            .filter(|end| *end <= rest.len())
            .ok_or_else(|| "the PNG has a chunk longer than the file".to_string())?;
        let kind = &rest[4..8];
        if !kind.iter().all(u8::is_ascii_alphabetic) {
            return Err("the PNG has an invalid chunk type".into());
        }
        let data = &rest[8..8 + length];
        let stored = u32::from_be_bytes([
            rest[8 + length],
            rest[9 + length],
            rest[10 + length],
            rest[11 + length],
        ]);
        let mut crc = crc32fast::Hasher::new();
        crc.update(kind);
        crc.update(data);
        if crc.finalize() != stored {
            return Err(format!(
                "the PNG's {} chunk has a bad CRC",
                String::from_utf8_lossy(kind)
            ));
        }
        if header.is_none() {
            if kind != b"IHDR" || length != 13 {
                return Err("the PNG does not begin with IHDR".into());
            }
            header = Some(Header {
                width: u32::from_be_bytes([data[0], data[1], data[2], data[3]]),
                height: u32::from_be_bytes([data[4], data[5], data[6], data[7]]),
                bit_depth: data[8],
                color_type: data[9],
                interlaced: data[12] == 1,
            });
        }
        if kind == b"acTL" {
            return Err("a figure must be a still image".into());
        }
        offset += end;
        if kind == b"IEND" {
            return if offset == bytes.len() {
                Ok(header.expect("IHDR came first"))
            } else {
                Err("the PNG has bytes after IEND".into())
            };
        }
    }
}

impl Header {
    fn check(&self) -> Result<(), String> {
        let side = 1..=MAX_DIMENSION;
        if !side.contains(&self.width) || !side.contains(&self.height) {
            return Err(format!(
                "the PNG measures {}x{}; each side must be from 1 to 10,000 pixels",
                self.width, self.height
            ));
        }
        let depths: &[u8] = match self.color_type {
            0 => &[1, 2, 4, 8, 16],
            2 | 4 | 6 => &[8, 16],
            3 => &[1, 2, 4, 8],
            other => return Err(format!("the PNG has an unknown color type {other}")),
        };
        if !depths.contains(&self.bit_depth) {
            return Err(format!(
                "the PNG's bit depth {} does not suit its color type {}",
                self.bit_depth, self.color_type
            ));
        }
        Ok(())
    }

    /// Filter bytes plus packed rows, for the whole image or each Adam7 pass.
    fn decoded_size(&self) -> u64 {
        let channels: u64 = match self.color_type {
            2 => 3,
            4 => 2,
            6 => 4,
            _ => 1,
        };
        let bits = channels * u64::from(self.bit_depth);
        let rows = |width: u64, height: u64| {
            if width == 0 || height == 0 {
                0
            } else {
                height * (1 + (width * bits).div_ceil(8))
            }
        };
        let (width, height) = (u64::from(self.width), u64::from(self.height));
        if !self.interlaced {
            return rows(width, height);
        }
        ADAM7
            .iter()
            .map(|&(x, y, dx, dy)| {
                rows(
                    width.saturating_sub(x).div_ceil(dx),
                    height.saturating_sub(y).div_ceil(dy),
                )
            })
            .sum()
    }
}

fn decode(bytes: &[u8]) -> Result<(), String> {
    let limit = usize::try_from(MAX_DECODED).expect("64 MiB fits in usize");
    let mut decoder =
        png::Decoder::new_with_limits(Cursor::new(bytes), png::Limits { bytes: limit });
    decoder.set_transformations(png::Transformations::IDENTITY);
    let problem = |error: png::DecodingError| format!("the PNG does not decode: {error}");
    let mut reader = decoder.read_info().map_err(problem)?;
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| "the PNG is too large to decode".to_string())?;
    let mut buffer = vec![0; size];
    let frame = reader.next_frame(&mut buffer).map_err(problem)?;
    if frame.color_type == png::ColorType::Indexed {
        let entries = reader
            .info()
            .palette
            .as_ref()
            .map_or(0, |palette| palette.len() / 3);
        let depth = frame.bit_depth as usize;
        let mask = u8::try_from((1u16 << depth) - 1).expect("palette depths are at most 8 bits");
        let width = usize::try_from(frame.width).expect("width fits in usize");
        for row in buffer[..frame.buffer_size()].chunks(frame.line_size) {
            for column in 0..width {
                let bit = column * depth;
                let index = usize::from((row[bit / 8] >> (8 - depth - bit % 8)) & mask);
                if index >= entries {
                    return Err(format!(
                        "the PNG uses palette index {index}, which its palette of {entries} does not define"
                    ));
                }
            }
        }
    }
    reader.finish().map_err(problem)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use png::{BitDepth, ColorType};

    fn encode(
        width: u32,
        height: u32,
        color: ColorType,
        palette: Option<&[u8]>,
        data: &[u8],
    ) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut out, width, height);
            encoder.set_color(color);
            encoder.set_depth(BitDepth::Eight);
            if let Some(palette) = palette {
                encoder.set_palette(palette.to_vec());
            }
            let mut writer = encoder.write_header().unwrap();
            writer.write_image_data(data).unwrap();
        }
        out
    }

    fn gray() -> Vec<u8> {
        encode(2, 2, ColorType::Grayscale, None, &[0, 64, 128, 255])
    }

    type Chunk = (Vec<u8>, Vec<u8>);

    fn chunks(bytes: &[u8]) -> Vec<Chunk> {
        let mut result = Vec::new();
        let mut offset = 8;
        while offset < bytes.len() {
            let length = u32::from_be_bytes(bytes[offset..offset + 4].try_into().unwrap()) as usize;
            let kind = bytes[offset + 4..offset + 8].to_vec();
            let data = bytes[offset + 8..offset + 8 + length].to_vec();
            result.push((kind, data));
            offset += 12 + length;
        }
        result
    }

    fn assemble(chunks: &[Chunk], corrupt: Option<usize>) -> Vec<u8> {
        let mut bytes = SIGNATURE.to_vec();
        for (index, (kind, data)) in chunks.iter().enumerate() {
            bytes.extend_from_slice(&u32::try_from(data.len()).unwrap().to_be_bytes());
            bytes.extend_from_slice(kind);
            bytes.extend_from_slice(data);
            let mut crc = crc32fast::Hasher::new();
            crc.update(kind);
            crc.update(data);
            let mut sum = crc.finalize();
            if corrupt == Some(index) {
                sum ^= 1;
            }
            bytes.extend_from_slice(&sum.to_be_bytes());
        }
        bytes
    }

    fn with_ihdr(bytes: &[u8], width: u32, height: u32, depth: u8, color: u8) -> Vec<u8> {
        let mut parts = chunks(bytes);
        let mut data = Vec::new();
        data.extend_from_slice(&width.to_be_bytes());
        data.extend_from_slice(&height.to_be_bytes());
        data.extend_from_slice(&[depth, color, 0, 0, 0]);
        parts[0].1 = data;
        assemble(&parts, None)
    }

    fn refused(bytes: &[u8], named: &str) {
        let problem = check(bytes).unwrap_err();
        assert!(problem.contains(named), "expected {named:?} in {problem:?}");
    }

    #[test]
    fn a_valid_png_passes() {
        check(&gray()).unwrap();
        let palette = [0, 0, 0, 255, 255, 255];
        check(&encode(1, 1, ColorType::Indexed, Some(&palette), &[1])).unwrap();
    }

    #[test]
    fn more_than_64_mib_is_refused() {
        let mut bytes = gray();
        bytes.resize(MAX_BYTES + 1, 0);
        refused(&bytes, "larger than 64 MiB");
    }

    #[test]
    fn a_file_without_the_signature_is_refused() {
        refused(b"GIF89a not a png at all", "not a PNG");
    }

    #[test]
    fn ihdr_must_come_first() {
        let mut parts = chunks(&gray());
        parts.insert(0, (b"tEXt".to_vec(), b"a\0b".to_vec()));
        refused(&assemble(&parts, None), "begin with IHDR");
    }

    #[test]
    fn an_animated_png_is_refused() {
        let mut parts = chunks(&gray());
        parts.insert(1, (b"acTL".to_vec(), vec![0, 0, 0, 1, 0, 0, 0, 0]));
        refused(&assemble(&parts, None), "still image");
    }

    #[test]
    fn nothing_may_follow_iend() {
        let mut bytes = gray();
        bytes.push(b'x');
        refused(&bytes, "after IEND");
    }

    #[test]
    fn a_bad_crc_is_refused_even_in_an_ancillary_chunk() {
        let mut parts = chunks(&gray());
        parts.insert(1, (b"tEXt".to_vec(), b"a\0b".to_vec()));
        check(&assemble(&parts, None)).unwrap();
        refused(&assemble(&parts, Some(1)), "bad CRC");
    }

    #[test]
    fn each_side_is_from_1_to_10000_pixels() {
        refused(&with_ihdr(&gray(), 0, 2, 8, 0), "each side");
        refused(&with_ihdr(&gray(), 2, 10_001, 8, 0), "each side");
    }

    #[test]
    fn a_decoded_size_over_the_bound_is_refused_before_decoding() {
        refused(
            &with_ihdr(&gray(), 10_000, 10_000, 16, 6),
            "more than 64 MiB",
        );
    }

    #[test]
    fn image_data_that_does_not_decode_is_refused() {
        refused(&with_ihdr(&gray(), 20, 20, 8, 0), "does not decode");
    }

    #[test]
    fn an_undefined_palette_index_is_refused() {
        let palette: Vec<u8> = (0..18).collect();
        let bytes = encode(1, 1, ColorType::Indexed, Some(&palette), &[5]);
        check(&bytes).unwrap();
        let mut parts = chunks(&bytes);
        let plte = parts.iter().position(|(kind, _)| kind == b"PLTE").unwrap();
        parts[plte].1 = vec![0, 0, 0];
        refused(&assemble(&parts, None), "palette index 5");
    }
}
