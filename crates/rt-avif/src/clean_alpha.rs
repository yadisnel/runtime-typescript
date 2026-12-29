//! The colours of the pixels that are not seen, changed by others that take fewer bytes, as `ravif` does it.

type Pixel = [u8; 4];

/// The weight of the colours of a pixel, more the less it hides, and its colours by that weight.
fn weighed(pixel: Pixel) -> (u32, [u32; 3]) {
    if pixel[3] == 0 {
        return (0, [0; 3]);
    }
    let weight = 256 - u32::from(pixel[3]);
    (weight, [pixel[0], pixel[1], pixel[2]].map(|value| u32::from(value) * weight))
}

/// `pixels`, in rows of `width`, with other colours where they are not seen; nothing when no pixel is partly seen beside
/// one that is not seen at all.
pub fn cleaned(pixels: &[Pixel], width: usize) -> Option<Vec<Pixel>> {
    let mut sum = [0_u64; 3];
    let mut weights = 0_u64;
    for (at, pixel) in pixels.iter().enumerate() {
        if matches!(pixel[3], 0 | u8::MAX) || around(pixels, width, at).iter().all(|near| near[3] != 0) {
            continue;
        }
        let (weight, colors) = weighed(*pixel);
        weights += u64::from(weight);
        for (total, color) in sum.iter_mut().zip(colors) {
            *total += u64::from(color);
        }
    }
    if weights == 0 {
        return None;
    }
    let neutral = sum.map(|total| (total / weights) as u8);
    Some(blurred(&bled(pixels, width, neutral), width))
}

/// The colours of the pixels that are seen carried to the ones around them that are not, so that what the encoder loses
/// is away from an edge that is seen.
fn bled(pixels: &[Pixel], width: usize, neutral: [u8; 3]) -> Vec<Pixel> {
    changed(pixels, width, |near, pixel| {
        let mut weights = 0;
        let mut sum = [0; 3];
        for (weight, colors) in near.iter().map(|pixel| weighed(*pixel)) {
            weights += weight;
            for (total, color) in sum.iter_mut().zip(colors) {
                *total += color;
            }
        }
        if weights == 0 {
            return [neutral[0], neutral[1], neutral[2], 0];
        }
        allowed(sum.map(|total| (total / weights) as u8), pixel)
    })
}

/// The pixels that are not seen without sharp edges between them.
fn blurred(pixels: &[Pixel], width: usize) -> Vec<Pixel> {
    changed(pixels, width, |near, pixel| {
        let mean = |channel: usize| (near.iter().map(|pixel| u16::from(pixel[channel])).sum::<u16>() / 9) as u8;
        allowed([mean(0), mean(1), mean(2)], pixel)
    })
}

/// Every pixel that something behind it goes through, as `change` gives it from the nine around it.
fn changed(pixels: &[Pixel], width: usize, change: impl Fn([Pixel; 9], Pixel) -> Pixel) -> Vec<Pixel> {
    let each = |(at, pixel): (usize, &Pixel)| match pixel[3] {
        u8::MAX => *pixel,
        _ => change(around(pixels, width, at), *pixel),
    };
    pixels.iter().enumerate().map(each).collect()
}

/// The pixel at `at` and the eight around it; the ones of the edge stand for those that there are not.
fn around(pixels: &[Pixel], width: usize, at: usize) -> [Pixel; 9] {
    let (x, y) = (at % width, at / width);
    let last = pixels.len() / width - 1;
    let columns = [x.saturating_sub(1), x, (x + 1).min(width - 1)];
    let rows = [y.saturating_sub(1), y, (y + 1).min(last)];
    std::array::from_fn(|index| pixels[rows[index / 3] * width + columns[index % 3]])
}

/// `colors` with the alpha of `pixel`, moved to the nearest ones that show as those of `pixel` with that alpha.
fn allowed(colors: [u8; 3], pixel: Pixel) -> Pixel {
    let alpha = pixel[3];
    if alpha == 0 {
        return [colors[0], colors[1], colors[2], 0];
    }
    let near = |channel: usize| {
        let (low, high) = same_shown(pixel[channel], alpha);
        colors[channel].max(low).min(high)
    };
    [near(0), near(1), near(2), alpha]
}

/// The colours that show as `value` once `alpha` multiplies them: the less it hides, the more there are.
fn same_shown(value: u8, alpha: u8) -> (u8, u8) {
    let alpha = u16::from(alpha);
    let rounded = u16::from(value) * alpha / 255 * 255;
    let low = ((rounded + 16) / alpha) as u8;
    let high = ((rounded + 239) / alpha) as u8;
    (low.min(value), high.max(value))
}

#[cfg(test)]
mod tests {
    use super::{cleaned, same_shown};

    #[test]
    fn the_range_grows_as_the_alpha_falls() {
        assert_eq!(same_shown(100, 255), (100, 100));
        assert_eq!(same_shown(100, 10), (78, 100));
        assert_eq!(same_shown(100, 2), (8, 119));
        assert_eq!(same_shown(100, 1), (16, 239));
        assert_eq!(same_shown(255, 1), (15, 255));
    }

    #[test]
    fn an_image_without_an_edge_between_seen_and_not_seen_stays() {
        assert_eq!(cleaned(&[[1, 2, 3, 255]; 9], 3), None);
        assert_eq!(cleaned(&[[1, 2, 3, 128]; 9], 3), None);
        assert_eq!(cleaned(&[[1, 2, 3, 0]; 9], 3), None);
    }

    #[test]
    fn what_is_not_seen_takes_the_colour_beside_it() {
        let row = [[200, 100, 50, 255], [200, 100, 50, 128], [0, 0, 0, 0], [0, 255, 0, 0]];
        let clean = cleaned(&row, row.len()).expect("a pixel partly seen beside one that is not");
        assert_eq!(clean[..2], row[..2]);
        assert_eq!(clean[2], [200, 100, 50, 0]);
        assert_eq!(clean[3], [200, 100, 50, 0]);
    }
}
