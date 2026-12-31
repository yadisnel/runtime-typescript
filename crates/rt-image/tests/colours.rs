//! The colours of files with an ICC profile. `colours/` has the 216 colours of six steps of each light and 256 greys, with
//! profiles of each kind that a script wrote, and beside each one the image in sRGB that `LittleCMS` 2.19 gives.

use std::fs;
use std::path::PathBuf;

use rt_image::{Error, Image, jpeg, png, webp};

const MOST: usize = 1 << 20;
/// Where the list of the tags of a profile is, and what a tag of the list has.
const TAGS: usize = 132;
const TAG: usize = 12;

fn file(name: &str) -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/colours").join(name);
    fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn read(name: &str) -> Image {
    png::decode(&file(name), MOST).unwrap_or_else(|error| panic!("{name}: {error}"))
}

/// The most that a colour of `image` differs from the one of `other`.
fn difference(image: &Image, other: &Image) -> u8 {
    assert_eq!((image.width(), image.height()), (other.width(), other.height()));
    image.pixels().iter().zip(other.pixels()).map(|(a, b)| a.abs_diff(*b)).max().unwrap_or_default()
}

#[test]
fn the_colours_of_a_png_are_those_of_srgb() {
    for name in ["p3", "adobe", "table", "full", "straight", "grey"] {
        let (found, seen) = (read(&format!("{name}.png")), read(&format!("{name}-seen.png")));
        assert!(difference(&found, &seen) <= 1, "{name}: {}", difference(&found, &seen));
    }
}

#[test]
fn a_profile_of_srgb_changes_nothing() {
    // The six steps of each light, as the file has them.
    let step = |place: usize| u8::try_from(place % 6 * 51).expect("a byte");
    let colours = (0..216).flat_map(|place| [step(place / 36), step(place / 6), step(place), u8::MAX]);
    assert_eq!(read("same.png").pixels(), colours.collect::<Vec<u8>>());
}

#[test]
fn a_jpeg_and_a_webp_have_their_profile_too() {
    let seen = read("p3-seen.png");
    assert!(difference(&webp::decode(&file("p3.webp"), MOST).expect("a WebP"), &seen) <= 1);
    // The JPEG has a block of 8 by 8 pixels for each colour, and loses a little.
    let jpeg = jpeg::decode(&file("p3.jpg"), MOST).expect("a JPEG");
    let (width, height) = (seen.width() as usize, seen.height() as usize);
    let at = |x: usize, y: usize| &jpeg.pixels()[((y * 8 + 4) * width * 8 + x * 8 + 4) * 4..][..4];
    let middles = (0..height).flat_map(|y| (0..width).flat_map(move |x| at(x, y).to_vec())).collect();
    let middles = Image::new(seen.width(), seen.height(), middles).expect("an image");
    assert!(difference(&middles, &seen) <= 6, "{}", difference(&middles, &seen));
}

/// The WebP of the colours with another profile, which goes after the 8 bytes of its chunk.
fn with(change: impl Fn(&mut [u8])) -> Result<Image, Error> {
    let mut bytes = file("p3.webp");
    let start = bytes.windows(4).position(|name| name == b"ICCP").expect("a profile") + 8;
    change(&mut bytes[start..]);
    webp::decode(&bytes, MOST)
}

#[test]
fn a_profile_that_is_not_right_is_left_out() {
    let (seen, plain) = (read("p3-seen.png"), read("same.png"));
    let place = |profile: &[u8], name: &[u8; 4]| {
        let entry = (0..8).map(|entry| TAGS + entry * TAG).find(|at| profile[*at..].starts_with(name)).expect("a tag");
        let start = profile[entry + 4..].first_chunk().expect("a place");
        (entry, u32::from_be_bytes(*start) as usize)
    };
    // Another kind of colour, a tag that is not there, one out of the profile, and a type that is not known.
    let of_inks = with(|profile| profile[16..20].copy_from_slice(b"CMYK"));
    let without = with(|profile| {
        let (entry, _) = place(profile, b"gTRC");
        profile[entry..entry + 4].copy_from_slice(b"none");
    });
    let outside = with(|profile| {
        let (entry, _) = place(profile, b"bXYZ");
        profile[entry + 4..entry + 8].fill(0xff);
    });
    let unknown = with(|profile| {
        let (_, start) = place(profile, b"rTRC");
        profile[start..start + 4].copy_from_slice(b"mABx");
    });
    let of_other_function = with(|profile| {
        let (_, start) = place(profile, b"rTRC");
        profile[start + 9] = 5;
    });
    for left_out in [of_inks, without, outside, unknown, of_other_function] {
        assert_eq!(left_out.expect("a WebP"), plain);
    }
    assert!(difference(&with(|_| ()).expect("a WebP"), &seen) <= 1);
}

#[test]
fn any_byte_of_a_profile_may_be_wrong() {
    let mut length = 0;
    let bytes = file("p3.webp");
    if let Some(at) = bytes.windows(4).position(|name| name == b"ICCP") {
        length = usize::from(bytes[at + 4]) + (usize::from(bytes[at + 5]) << 8);
    }
    assert!(length > 300, "{length}");
    for place in 0..length {
        for value in [0, 0x7f, 0xff] {
            // The image is there, with these colours or others.
            let image = with(|profile| profile[place] = value).expect("a WebP");
            assert_eq!((image.width(), image.height()), (18, 12), "{place}");
        }
    }
}
