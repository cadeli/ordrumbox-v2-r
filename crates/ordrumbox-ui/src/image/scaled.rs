//! An image at a height it is drawn at, each pixel the average of the source
//! pixels it covers (weighted by their opacity), so that a logo shrunk to a
//! few pixels stays smooth: made once, drawn at every frame.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use super::Image;
use crate::theme::Rgb;

/// An image as drawn: `width` pixels wide, the colour and opacity of each
/// pixel row by row, `None` where it is transparent.
#[derive(Debug, PartialEq, Eq)]
pub struct Scaled {
    pub width: usize,
    pub pixels: Vec<Option<(Rgb, u8)>>,
}

/// The images at the heights they are drawn at (the logo, the DJ), each
/// made at its first use.
#[derive(Debug, Default)]
pub struct ScaledCache {
    /// By the image's pixels (where they are, how many) and its height.
    made: RefCell<HashMap<(usize, usize, i32), Rc<Scaled>>>,
}

/// The most images kept: those of a window being resized are not.
const MOST_KEPT: usize = 32;

impl ScaledCache {
    /// `image`, `height` pixels high, its aspect kept.
    pub fn image(&self, image: &Image, height: i32) -> Rc<Scaled> {
        let key = (image.rgba.as_ptr().addr(), image.rgba.len(), height);
        let mut made = self.made.borrow_mut();
        if made.len() >= MOST_KEPT && !made.contains_key(&key) {
            made.clear();
        }
        made.entry(key).or_insert_with(|| Rc::new(Scaled::new(image, height))).clone()
    }
}

impl Scaled {
    /// `image`, `height` pixels high, its aspect kept.
    #[must_use]
    pub fn new(image: &Image, height: i32) -> Self {
        let (source_w, source_h) = image.size();
        let (Ok(w), Ok(h)) = (usize::try_from(image.width_for(height)), usize::try_from(height)) else {
            return Self { width: 0, pixels: Vec::new() };
        };
        if w == 0 || h == 0 {
            return Self { width: 0, pixels: Vec::new() };
        }
        // The source pixels `[from, to)` that drawn pixel `i` of `n` covers, one at least.
        let span = |i: usize, n: usize, source: usize| {
            let from = i * source / n;
            (from, ((i + 1) * source / n).max(from + 1))
        };
        let pixels = (0..h).flat_map(|row| {
            let rows = span(row, h, source_h);
            (0..w).map(move |col| average(image, span(col, w, source_w), rows))
        });
        Self { width: w, pixels: pixels.collect() }
    }
}

/// The average colour and opacity of the source pixels `[x0, x1) × [y0, y1)`,
/// the colour weighted by opacity; `None` where they are all transparent.
fn average(image: &Image, (x0, x1): (usize, usize), (y0, y1): (usize, usize)) -> Option<(Rgb, u8)> {
    let (mut sum, mut red, mut green, mut blue, mut count) = (0u64, 0u64, 0u64, 0u64, 0u64);
    for y in y0..y1 {
        for x in x0..x1 {
            count += 1;
            let Some((color, alpha)) = image.pixel(x, y) else { continue };
            let a = u64::from(alpha);
            sum += a;
            red += a * u64::from(color >> 16 & 0xff);
            green += a * u64::from(color >> 8 & 0xff);
            blue += a * u64::from(color & 0xff);
        }
    }
    if sum == 0 {
        return None;
    }
    let channel = |c: u64| u32::try_from(c / sum).unwrap_or(0xff).min(0xff);
    let alpha = u8::try_from(sum / count).unwrap_or(u8::MAX);
    Some((channel(red) << 16 | channel(green) << 8 | channel(blue), alpha))
}
