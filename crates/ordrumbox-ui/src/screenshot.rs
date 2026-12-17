//! The first frame kept as a BMP file (`ORDRUMBOX_SCREENSHOT`), to check a
//! layout without a screen capture: 24 bits, no image crate to depend on.

use std::io;
use std::path::Path;

/// The BMP header's size: the file header (14 bytes) and the info header (40).
const HEADER_SIZE: usize = 54;
/// 72 dpi, in pixels a metre.
const PIXELS_PER_METRE: u32 = 2835;

/// Save the `0x00RRGGBB` pixels of a `width` × `height` frame to `path`.
pub fn save(path: impl AsRef<Path>, pixels: &[u32], width: usize, height: usize) -> io::Result<()> {
    crate::store::write_atomic(path.as_ref(), to_bmp(pixels, width, height)?)
}

/// The frame as a BMP file: rows from the bottom up, each padded to four bytes.
fn to_bmp(pixels: &[u32], width: usize, height: usize) -> io::Result<Vec<u8>> {
    if width.checked_mul(height) != Some(pixels.len()) {
        let size = format!("{} pixels for a {width} × {height} frame", pixels.len());
        return Err(io::Error::new(io::ErrorKind::InvalidInput, size));
    }
    let pad = (4 - width * 3 % 4) % 4;
    let data_size = (width * 3 + pad) * height;
    let too_big = |_| io::Error::new(io::ErrorKind::InvalidInput, "frame too big for a BMP file");
    let field = |value: usize| u32::try_from(value).map_err(too_big);
    let mut out = Vec::with_capacity(HEADER_SIZE + data_size);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&field(HEADER_SIZE + data_size)?.to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&field(HEADER_SIZE)?.to_le_bytes());
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&field(width)?.to_le_bytes());
    out.extend_from_slice(&field(height)?.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // one plane
    out.extend_from_slice(&24u16.to_le_bytes()); // bits per pixel
    out.extend_from_slice(&[0; 4]); // BI_RGB, no compression
    out.extend_from_slice(&field(data_size)?.to_le_bytes());
    out.extend_from_slice(&PIXELS_PER_METRE.to_le_bytes());
    out.extend_from_slice(&PIXELS_PER_METRE.to_le_bytes());
    out.extend_from_slice(&[0; 8]);
    if width > 0 {
        for row in pixels.chunks_exact(width).rev() {
            for &c in row {
                out.extend_from_slice(&[c as u8, (c >> 8) as u8, (c >> 16) as u8]);
            }
            out.extend(std::iter::repeat_n(0u8, pad));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_is_written_as_24_bit_bottom_up_rows() {
        // Two rows of two pixels: red then green, blue then white, each row padded to four bytes.
        let bytes = to_bmp(&[0xff0000, 0x00ff00, 0x0000ff, 0xffffff], 2, 2).unwrap();
        assert_eq!(&bytes[..2], b"BM");
        assert_eq!(u32::from_le_bytes(bytes[2..6].try_into().unwrap()), 54 + 16);
        assert_eq!(&bytes[54..62], &[255, 0, 0, 255, 255, 255, 0, 0], "the bottom row first");
        assert_eq!(&bytes[62..], &[0, 0, 255, 0, 255, 0, 0, 0]); // BGR, BGR, pad
    }

    #[test]
    fn a_frame_of_the_wrong_size_is_refused() {
        let error = to_bmp(&[0; 3], 2, 2).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
    }

    #[test]
    fn the_file_is_saved_where_asked() {
        let dir = ordrumbox_test_support::scratch_dir("screenshot");
        let path = dir.join("screenshot.bmp");
        save(&path, &[0], 1, 1).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(bytes.len(), 54 + 4);
    }
}
