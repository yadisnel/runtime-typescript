//! The colours of a file as those of sRGB, which are the ones that an [`Image`](crate::Image) has. The ICC profiles that
//! are read (ISO 15076-1) are those of three curves and a matrix, which cameras, telephones and screens have, and those of
//! greys. The arithmetic of a pixel is of integers, so every machine gives the same bytes.

use crate::bytes::Bytes;
use crate::resize::rounded;
use crate::{CHANNELS, index};

/// Where the header of a profile says its kind of colour, and where its list of tags is.
const KIND: usize = 16;
const TAGS: usize = 128;
/// The bits after the point of the numbers of a profile.
const POINT: f64 = 65_536.0;
/// The greatest amount of light, and the bits after the point of what mixes the three.
const MOST: i64 = 65_535;
const BITS: u32 = 16;
/// The light of the space of the profiles, whose white is D50, as that of the three colours of sRGB.
const TO_SRGB: [[f64; 3]; 3] = [
    [3.133_856_1, -1.616_866_7, -0.490_614_6],
    [-0.978_768_4, 1.916_141_5, 0.033_454],
    [0.071_945_3, -0.228_991_4, 1.405_242_7],
];

/// How the colours of a file become those of sRGB.
#[derive(Debug)]
pub(crate) struct Profile {
    /// The light of each byte of each colour.
    light: [Vec<i64>; 3],
    /// How much light of each colour of the file each one of sRGB has; none for the greys.
    mix: Option<[[i64; 3]; 3]>,
    /// The byte of each amount of light in sRGB.
    bytes: Vec<u8>,
}

impl Profile {
    /// The one of the ICC profile `icc`. There is none when it is of another kind, when it is not right, which the browsers
    /// leave out too, or when its colours are already those of sRGB.
    pub fn of(icc: &[u8]) -> Option<Self> {
        let (light, mix) = match icc.get(KIND..KIND + 4)? {
            b"RGB " => {
                let light = [*b"rTRC", *b"gTRC", *b"bTRC"].map(|name| curve(tag(icc, name)?));
                let [Some(red), Some(green), Some(blue)] = light else { return None };
                let [Some(x), Some(y), Some(z)] = [*b"rXYZ", *b"gXYZ", *b"bXYZ"].map(|name| place(tag(icc, name)?))
                else {
                    return None;
                };
                let mix = TO_SRGB.map(|row| {
                    [x, y, z].map(|colour| {
                        rounded(row.iter().zip(colour).map(|(a, b)| a * b).sum::<f64>() * f64::from(1 << BITS))
                    })
                });
                ([red, green, blue], Some(mix))
            }
            b"GRAY" => {
                let light = curve(tag(icc, *b"kTRC")?)?;
                ([light.clone(), light.clone(), light], None)
            }
            _ => return None,
        };
        let profile = Self { light, mix, bytes: bytes() };
        (!profile.is_srgb()).then_some(profile)
    }

    /// Gives `pixels` the colours of sRGB. One that sRGB does not have gets the nearest amount of each light.
    pub fn apply(&self, pixels: &mut [u8]) {
        for pixel in pixels.as_chunks_mut::<CHANNELS>().0 {
            let [red, green, blue, _] = *pixel;
            let [red, green, blue] = self.seen([red, green, blue]);
            (pixel[0], pixel[1], pixel[2]) = (red, green, blue);
        }
    }

    fn seen(&self, colour: [u8; 3]) -> [u8; 3] {
        let light = [0, 1, 2].map(|place| self.light[place][usize::from(colour[place])]);
        let mixed = self.mix.map_or(light, |mix| {
            mix.map(|row| (row[0] * light[0] + row[1] * light[1] + row[2] * light[2] + (1 << (BITS - 1))) >> BITS)
        });
        mixed.map(|light| self.bytes[usize::try_from(light.clamp(0, MOST)).unwrap_or(0)])
    }

    /// Whether the greys and the pure colours stay as they are, but for what rounding changes.
    fn is_srgb(&self) -> bool {
        (0..=u8::MAX).all(|byte| {
            [[byte; 3], [byte, 0, 0], [0, byte, 0], [0, 0, byte]]
                .iter()
                .all(|colour| self.seen(*colour).iter().zip(colour).all(|(seen, own)| seen.abs_diff(*own) <= 1))
        })
    }
}

/// The bytes of the tag `name` of a profile.
fn tag(icc: &[u8], name: [u8; 4]) -> Option<&[u8]> {
    let mut list = Bytes(icc.get(TAGS..)?);
    let count = u32::from_be_bytes(list.array().ok()?);
    (0..count).map_while(|_| list.array::<12>().ok()).find_map(|entry| {
        let mut entry = Bytes(entry.strip_prefix(&name)?);
        let start = index(u32::from_be_bytes(entry.array().ok()?));
        let length = index(u32::from_be_bytes(entry.array().ok()?));
        icc.get(start..start.checked_add(length)?)
    })
}

/// A number of a profile, with a sign and 16 bits after its point.
fn number(bytes: &mut Bytes<'_>) -> Option<f64> {
    Some(f64::from(i32::from_be_bytes(bytes.array().ok()?)) / POINT)
}

/// The place of a colour in the space of the profiles.
fn place(tag: &[u8]) -> Option<[f64; 3]> {
    let mut numbers = Bytes(tag.strip_prefix(b"XYZ \0\0\0\0")?);
    Some([number(&mut numbers)?, number(&mut numbers)?, number(&mut numbers)?])
}

/// The light of each byte of a colour, by its curve.
fn curve(tag: &[u8]) -> Option<Vec<i64>> {
    let (kind, rest) = tag.split_first_chunk::<8>()?;
    let mut rest = Bytes(rest);
    match kind {
        b"curv\0\0\0\0" => {
            let count = index(u32::from_be_bytes(rest.array().ok()?));
            if count < 2 {
                let power = rest.array().map_or(1.0, |bytes| f64::from(u16::from_be_bytes(bytes)) / 256.0);
                return Some(lights(|value| rt_libm::pow(value, if count == 0 { 1.0 } else { power })));
            }
            let (table, _) = rest.take(count.checked_mul(2)?).ok()?.as_chunks::<2>();
            Some(from_table(table))
        }
        b"para\0\0\0\0" => {
            let [_, kind, _, _] = rest.array().ok()?;
            let given = [1, 3, 4, 5, 7].get(usize::from(kind)).copied()?;
            let mut numbers = [0.0; 7];
            for value in numbers.iter_mut().take(given) {
                *value = number(&mut rest)?;
            }
            Some(lights(parametric(kind, numbers)))
        }
        _ => None,
    }
}

/// The function `kind` of a parametric curve.
fn parametric(kind: u8, [power, slope, start, more, limit, above, below]: [f64; 7]) -> impl Fn(f64) -> f64 {
    move |x| {
        let raised = rt_libm::pow((slope * x + start).max(0.0), power);
        match kind {
            0 => rt_libm::pow(x, power),
            1 => raised,
            2 => raised + more,
            _ if x < limit => more * x + below,
            _ => raised + above,
        }
    }
}

/// The light of each byte in a curve of points at the same distance, with a line between each two.
fn from_table(table: &[[u8; 2]]) -> Vec<i64> {
    let last = table.len() - 1;
    let light = |byte: usize| {
        let (place, after) = (byte * last / 255, byte * last % 255);
        let at = |place: usize| i64::from(u16::from_be_bytes(table[place.min(last)]));
        let after = i64::try_from(after).unwrap_or(0);
        (at(place) * (255 - after) + at(place + 1) * after + 127) / 255
    };
    (0..256).map(light).collect()
}

/// The light that `curve` gives to each byte, both from 0 to 1.
fn lights(curve: impl Fn(f64) -> f64) -> Vec<i64> {
    let light = |byte: u8| rounded(curve(f64::from(byte) / 255.0).clamp(0.0, 1.0) * 65_535.0);
    (0..=u8::MAX).map(light).collect()
}

/// The byte of each amount of light in sRGB.
fn bytes() -> Vec<u8> {
    let light = |value: f64| {
        if value <= 0.040_45 { value / 12.92 } else { rt_libm::pow((value + 0.055) / 1.055, 2.4) }
    };
    // A byte begins half a step before its own light.
    let starts = (1..=u8::MAX).map(|byte| (byte, rounded(light((f64::from(byte) - 0.5) / 255.0) * 65_535.0)));
    let mut starts = starts.peekable();
    let mut byte = 0;
    let of_light = |amount: i64| {
        while let Some((next, _)) = starts.next_if(|(_, start)| *start <= amount) {
            byte = next;
        }
        byte
    };
    (0..=MOST).map(of_light).collect()
}
