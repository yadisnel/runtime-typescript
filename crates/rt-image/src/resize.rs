//! The same image at another size, with the filter of Lanczos of three lobes. The arithmetic is of integers
//! and the sines are those of `rt-libm`, so every machine gives the same bytes and the cache of a build may be shared.

use std::collections::VecDeque;
use std::f64::consts::PI;

use crate::{CHANNELS, Image, index};

/// The lobes of the filter at each side.
const LOBES: f64 = 3.0;
/// The bits after the point of a weight.
const BITS: u32 = 16;
/// The bits after the point that a value keeps between the two directions, so it is rounded once.
const KEPT: u32 = 8;

/// `image` with `width` by `height` pixels, each at least one.
#[must_use]
pub fn resized(image: &Image, width: u32, height: u32) -> Image {
    let (width, height) = (width.max(1), height.max(1));
    if (width, height) == (image.width, image.height) {
        return image.clone();
    }
    let columns = taps(image.width, width);
    let length = index(width) * CHANNELS;
    let mut pixels = Vec::with_capacity(length * index(height));
    // Only the rows that the next one comes from are kept, since their values take many times what the image does.
    let mut rows = image.pixels.chunks_exact(index(image.width) * CHANNELS).map(|row| across(row, &columns));
    let mut near: VecDeque<Vec<i64>> = VecDeque::new();
    let mut start = 0;
    for (first, weights) in taps(image.height, height) {
        while start < first {
            if near.pop_front().is_none() {
                rows.next();
            }
            start += 1;
        }
        let missing = weights.len().saturating_sub(near.len());
        near.extend(rows.by_ref().take(missing));
        pixels.extend(down(&near, length, &weights).as_chunks().0.iter().flat_map(|value| plain(*value)));
    }
    Image { width, height, pixels }
}

/// The source pixels of each new one: the first, and the weights from it, which add up to one.
fn taps(from: u32, to: u32) -> Vec<(usize, Vec<i64>)> {
    let ratio = f64::from(from) / f64::from(to);
    // To make an image smaller the filter covers all that a new pixel comes from.
    let scale = ratio.max(1.0);
    // The first pixel of each one is never before that of the last one.
    let mut least = 0;
    let tap = |place: u32| {
        let centre = (f64::from(place) + 0.5) * ratio - 0.5;
        let first = (least..from).find(|at| f64::from(*at) > centre - LOBES * scale).unwrap_or(from - 1);
        least = first;
        let covered = (first..from).take_while(|at| *at == first || f64::from(*at) < centre + LOBES * scale);
        let weights: Vec<f64> = covered.map(|at| lanczos((f64::from(at) - centre) / scale)).collect();
        let sum: f64 = weights.iter().sum();
        let mut fixed: Vec<i64> = weights.iter().map(|weight| rounded(weight / sum * f64::from(1 << BITS))).collect();
        // What rounding leaves goes to the greatest weight, so a plain colour stays as it was.
        let rest = (1 << BITS) - fixed.iter().sum::<i64>();
        if let Some(greatest) = fixed.iter_mut().max() {
            *greatest += rest;
        }
        (index(first), fixed)
    };
    (0..to).map(tap).collect()
}

fn lanczos(x: f64) -> f64 {
    if x == 0.0 {
        1.0
    } else if x.abs() >= LOBES {
        0.0
    } else {
        let angle = PI * x;
        LOBES * rt_libm::sin(angle) * rt_libm::sin(angle / LOBES) / (angle * angle)
    }
}

/// `value`, under 2 to the power of 31, as the nearest integer. After this sum its last bits are those of the integer.
pub(crate) fn rounded(value: f64) -> i64 {
    const MAGIC: f64 = 6_755_399_441_055_744.0;
    let [a, b, c, d, ..] = (value + MAGIC).to_bits().to_le_bytes();
    i32::from_le_bytes([a, b, c, d]).into()
}

/// A pixel with each colour multiplied by the alpha, so what is not seen does not stain what is beside it.
fn premultiplied(pixel: [u8; CHANNELS]) -> [i64; CHANNELS] {
    let [red, green, blue, alpha] = pixel.map(i64::from);
    // A colour has 255 times the scale of its alpha, which takes the same.
    [red * alpha, green * alpha, blue * alpha, alpha * 255]
}

/// A row with another width.
fn across(row: &[u8], taps: &[(usize, Vec<i64>)]) -> Vec<i64> {
    let row: Vec<[i64; CHANNELS]> = row.as_chunks().0.iter().map(|pixel| premultiplied(*pixel)).collect();
    let mut out = Vec::with_capacity(taps.len() * CHANNELS);
    for (first, weights) in taps {
        let near = row[*first..].iter().zip(weights);
        let sums = near.fold([0; CHANNELS], |sums, (pixel, weight)| added(sums, pixel, *weight));
        out.extend(sums.map(|sum| (sum + (1 << (BITS - KEPT - 1))) >> (BITS - KEPT)));
    }
    out
}

/// The row of `length` values that comes from those `near` with their `weights`.
fn down(near: &VecDeque<Vec<i64>>, length: usize, weights: &[i64]) -> Vec<i64> {
    let mut sums = vec![0; length];
    for (row, weight) in near.iter().zip(weights) {
        for (sum, value) in sums.iter_mut().zip(row) {
            *sum += value * weight;
        }
    }
    sums.iter().map(|sum| (sum + (1 << (BITS + KEPT - 1))) >> (BITS + KEPT)).collect()
}

fn added(sums: [i64; CHANNELS], pixel: &[i64; CHANNELS], weight: i64) -> [i64; CHANNELS] {
    [0, 1, 2, 3].map(|place| sums[place] + pixel[place] * weight)
}

/// The bytes of a pixel whose colours are multiplied by its alpha.
fn plain([red, green, blue, alpha]: [i64; CHANNELS]) -> [u8; CHANNELS] {
    let byte = |value: i64| u8::try_from(value.clamp(0, 255)).unwrap_or(u8::MAX);
    let seen = byte((alpha + 127) / 255);
    if seen == 0 {
        return [0; CHANNELS];
    }
    let colour = |value: i64| byte((value * 255 + alpha / 2) / alpha);
    [colour(red), colour(green), colour(blue), seen]
}
