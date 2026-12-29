//! The same image at another size, with the filter of Lanczos of three lobes (045 FR-003). The arithmetic is of integers
//! and the sines are those of `rt-libm`, so every machine gives the same bytes and the cache of a build may be shared.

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
    let rows = across(&premultiplied(image), index(image.width), &taps(image.width, width));
    let values = down(&rows, index(width), &taps(image.height, height));
    let pixels = values.as_chunks().0.iter().flat_map(|value| plain(*value));
    Image { width, height, pixels: pixels.collect() }
}

/// The source pixels of each new one: the first, and the weights from it, which add up to one.
fn taps(from: u32, to: u32) -> Vec<(usize, Vec<i64>)> {
    let ratio = f64::from(from) / f64::from(to);
    // To make an image smaller the filter covers all that a new pixel comes from.
    let scale = ratio.max(1.0);
    let tap = |place: u32| {
        let centre = (f64::from(place) + 0.5) * ratio - 0.5;
        let mut near = (0..from).skip_while(|at| f64::from(*at) <= centre - LOBES * scale);
        let first = near.next().unwrap_or(from - 1);
        let last = (first..from).take_while(|at| *at == first || f64::from(*at) < centre + LOBES * scale);
        let weights: Vec<f64> = last.map(|at| lanczos((f64::from(at) - centre) / scale)).collect();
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
fn rounded(value: f64) -> i64 {
    const MAGIC: f64 = 6_755_399_441_055_744.0;
    let [a, b, c, d, ..] = (value + MAGIC).to_bits().to_le_bytes();
    i32::from_le_bytes([a, b, c, d]).into()
}

/// The pixels with each colour multiplied by the alpha, so what is not seen does not stain what is beside it.
fn premultiplied(image: &Image) -> Vec<i64> {
    let pixel = |pixel: &[u8; CHANNELS]| {
        let alpha = i64::from(pixel[3]);
        // A colour has 255 times the scale of its alpha, which takes the same.
        [0, 1, 2].map(|place| i64::from(pixel[place]) * alpha).into_iter().chain([alpha * 255]).collect::<Vec<_>>()
    };
    image.pixels.as_chunks().0.iter().flat_map(pixel).collect()
}

fn across(values: &[i64], width: usize, taps: &[(usize, Vec<i64>)]) -> Vec<i64> {
    let mut out = Vec::with_capacity(values.len() / width * taps.len());
    for row in values.chunks_exact(width * CHANNELS) {
        for (first, weights) in taps {
            let near = row[first * CHANNELS..].as_chunks().0.iter().zip(weights);
            let sums = near.fold([0; CHANNELS], |sums, (pixel, weight)| added(sums, pixel, *weight));
            out.extend(sums.map(|sum| (sum + (1 << (BITS - KEPT - 1))) >> (BITS - KEPT)));
        }
    }
    out
}

fn down(values: &[i64], width: usize, taps: &[(usize, Vec<i64>)]) -> Vec<i64> {
    let length = width * CHANNELS;
    let mut out = Vec::with_capacity(length * taps.len());
    for (first, weights) in taps {
        let mut sums = vec![0; length];
        for (row, weight) in values[first * length..].chunks_exact(length).zip(weights) {
            for (sum, value) in sums.iter_mut().zip(row) {
                *sum += value * weight;
            }
        }
        out.extend(sums.iter().map(|sum| (sum + (1 << (BITS + KEPT - 1))) >> (BITS + KEPT)));
    }
    out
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
