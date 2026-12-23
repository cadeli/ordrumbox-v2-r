//! An image at another size, each pixel weighted from the source pixels
//! round it: smooth larger as well as smaller, made once and drawn often.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use super::{Face, Image};

/// An image as drawn: `width` pixels wide, colour (`0x00RRGGBB`) and
/// opacity of each, row by row.
#[derive(Debug, PartialEq, Eq)]
pub struct Resampled {
    pub width: usize,
    pub pixels: Vec<(u32, u8)>,
}

/// The faces at the sizes they are drawn at, each made at its
/// first use.
#[derive(Debug, Default)]
pub struct FaceCache {
    made: RefCell<HashMap<(Face, usize), Rc<Resampled>>>,
}

/// The most faces kept: those of a window being resized are not.
const MOST_KEPT: usize = 64;

impl FaceCache {
    /// `face`, `width` pixels wide, its aspect kept.
    pub fn face(&self, face: Face, width: usize) -> Rc<Resampled> {
        let mut made = self.made.borrow_mut();
        if made.len() >= MOST_KEPT && !made.contains_key(&(face, width)) {
            made.clear();
        }
        made.entry((face, width)).or_insert_with(|| Rc::new(resampled(&face.image(), width))).clone()
    }
}

/// `image`, `width` pixels wide, its aspect kept.
fn resampled(image: &Image, width: usize) -> Resampled {
    let (source_w, source_h) = image.size();
    let height = width * source_h / source_w.max(1);
    let along = |size: usize, source: usize| (0..size).map(|i| weights(i, size, source)).collect::<Vec<_>>();
    let (columns, rows) = (along(width, source_w), along(height, source_h));
    let pixels = rows.iter().flat_map(|row| columns.iter().map(|column| blended(image, column, row)));
    Resampled { width, pixels: pixels.collect() }
}

/// The source pixels, of `source`, that pixel `i` of `size` is made of, and
/// the weight of each: less the further from it, over the width of a pixel
/// of the smaller image.
fn weights(i: usize, size: usize, source: usize) -> Vec<(usize, f32)> {
    let ratio = source as f32 / size.max(1) as f32;
    let (center, reach) = ((i as f32 + 0.5) * ratio, ratio.max(1.0));
    // Truncated: whole pixels, inside the image.
    let (first, last) = ((center - reach).max(0.0) as usize, (center + reach).min(source as f32) as usize);
    let weighted = (first..=last.min(source.saturating_sub(1)))
        .map(|at| (at, 1.0 - (at as f32 + 0.5 - center).abs() / reach))
        .filter(|(_, weight)| *weight > 0.0);
    weighted.collect()
}

/// The colour, weighted by opacity too, and the opacity of the source pixels of `columns` × `rows`.
fn blended(image: &Image, columns: &[(usize, f32)], rows: &[(usize, f32)]) -> (u32, u8) {
    let (mut channels, mut opacity, mut total) = ([0.0f32; 3], 0.0f32, 0.0f32);
    for &(y, row) in rows {
        for &(x, column) in columns {
            let Some((color, alpha)) = image.pixel(x, y) else { continue };
            let weight = row * column;
            let opaque = weight * f32::from(alpha);
            total += weight;
            opacity += opaque;
            for (sum, byte) in channels.iter_mut().zip(color.to_be_bytes().into_iter().skip(1)) {
                *sum += opaque * f32::from(byte);
            }
        }
    }
    if opacity <= 0.0 {
        return (0, 0);
    }
    // Rounded to a byte: the casts saturate.
    let [r, g, b] = channels.map(|sum| (sum / opacity).round() as u8);
    (u32::from_be_bytes([0, r, g, b]), (opacity / total).round() as u8)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image::Musician;

    #[test]
    fn a_face_keeps_its_ground_and_its_corners_at_every_size() {
        let cache = FaceCache::default();
        for size in [100, 256, 312] {
            let face = cache.face(Face::Bred(1), size);
            assert_eq!(face.pixels.len(), size * size);
            assert_eq!(face.pixels[0].1, 0, "a transparent corner at {size}");
            // Between the two grooves of its record.
            let ground = face.pixels[size / 2 * size + size * 21 / 256];
            assert_eq!(ground, (0x00FF_4B3E, 255), "the record at {size}");
        }
        let drummer = cache.face(Face::Playing(Musician::Drummer, 0), 144);
        assert_eq!(drummer.pixels.len(), 144 * 160, "its aspect kept");
        assert!(Rc::ptr_eq(&cache.face(Face::Bred(1), 100), &cache.face(Face::Bred(1), 100)), "made once");
    }
}
