//! The files that the encoder writes. `ffmpeg` and ImageIO of macOS read the images of [`EXPECTED`] from them: at a quality
//! of 70, their colours are at 41 dB of the ones that went in and their alpha at one level.

use rt_avif::{BEST_QUALITY, CHANNELS, Error, FASTEST, Options, encode};

/// An image with a slope, an edge and, when it is not opaque, a hole with a soft side.
fn drawing(width: u32, height: u32, opaque: bool) -> Vec<u8> {
    let pixel = |x: u32, y: u32| {
        let edge = if x * 2 > width { 200 } else { 30 };
        let alpha = if opaque { 255 } else { (x * 40).min(255) };
        [x * 255 / width, y * 255 / height, edge, alpha].map(|value| value as u8)
    };
    (0..height).flat_map(|y| (0..width).flat_map(move |x| pixel(x, y))).collect()
}

/// The boxes of `bytes` with their names and what is in them.
fn boxes(mut bytes: &[u8]) -> Vec<(&[u8], &[u8])> {
    let mut found = Vec::new();
    while let Some((size, _)) = bytes.split_first_chunk() {
        let (this, rest) = bytes.split_at(u32::from_be_bytes(*size) as usize);
        found.push((&this[4..8], &this[8..]));
        bytes = rest;
    }
    found
}

/// What the box `name` has.
fn inside<'a>(bytes: &'a [u8], name: &[u8]) -> &'a [u8] {
    let found = boxes(bytes).into_iter().find(|(this, _)| *this == name);
    found.unwrap_or_else(|| panic!("no box {}", String::from_utf8_lossy(name))).1
}

/// The data of each picture, by the places that the file gives for them.
fn pictures(file: &[u8]) -> Vec<&[u8]> {
    let places = &inside(&inside(file, b"meta")[4..], b"iloc")[8..];
    let (entries, rest) = places.as_chunks::<14>();
    assert!(rest.is_empty());
    let number = |bytes: &[u8]| bytes.iter().fold(0, |value, byte| value << 8 | usize::from(*byte));
    entries.iter().map(|entry| &file[number(&entry[6..10])..][..number(&entry[10..])]).collect()
}

const CHOSEN: Options = Options { quality: 70, speed: 6 };

#[test]
fn an_opaque_image_has_one_picture() {
    let file = encode(&drawing(40, 25, true), 40, 25, CHOSEN).expect("a file");
    assert_eq!(boxes(&file).iter().map(|(name, _)| *name).collect::<Vec<_>>(), [b"ftyp", b"meta", b"mdat"]);
    assert_eq!(pictures(&file), [inside(&file, b"mdat")]);
    let shared = inside(inside(&inside(&file, b"meta")[4..], b"iprp"), b"ipco");
    assert_eq!(inside(shared, b"ispe"), [0, 0, 0, 0, 0, 0, 0, 40, 0, 0, 0, 25]);
    assert!(!boxes(shared).iter().any(|(name, _)| *name == b"auxC"));
}

#[test]
fn an_image_with_alpha_has_it_before_the_colours() {
    let file = encode(&drawing(40, 25, false), 40, 25, CHOSEN).expect("a file");
    let data = inside(&file, b"mdat");
    let [alpha, color] = pictures(&file)[..] else { panic!("two pictures") };
    assert_eq!([alpha, color].concat(), data);
    let shared = inside(inside(&inside(&file, b"meta")[4..], b"iprp"), b"ipco");
    assert_eq!(inside(shared, b"auxC")[4..], *b"urn:mpeg:mpegB:cicp:systems:auxiliary:alpha\0");
}

#[test]
fn the_same_image_gives_the_same_bytes() {
    let speeds = [(1, 0), (30, 2), (55, 4), (70, 6), (85, 8), (100, 10)];
    let found = speeds.map(|(quality, speed)| {
        let options = Options { quality, speed };
        [(33, 47, true), (64, 20, false)].map(|(width, height, opaque)| {
            let file = encode(&drawing(width, height, opaque), width, height, options).expect("a file");
            (file.len(), rt_hash::crc32(&file))
        })
    });
    assert_eq!(found, EXPECTED);
}

#[test]
fn any_size_from_one_pixel_is_an_image() {
    for (width, height) in [(1, 1), (1, 9), (9, 1), (7, 8), (65, 3), (130, 129)] {
        for opaque in [true, false] {
            let file = encode(&drawing(width, height, opaque), width, height, CHOSEN);
            let count = pictures(&file.expect("a file")).len();
            assert!(count == 1 || !opaque, "{width} by {height}");
        }
    }
}

#[test]
fn what_is_over_the_best_is_the_best() {
    let image = drawing(16, 16, true);
    let of = |quality, speed| encode(&image, 16, 16, Options { quality, speed });
    assert_eq!(of(255, 255), of(BEST_QUALITY, FASTEST));
    assert_eq!(of(0, 10), of(1, 10));
}

#[test]
fn what_is_not_an_image_gives_an_error() {
    let image = drawing(4, 4, true);
    assert_eq!(encode(&image, 4, 5, CHOSEN), Err(Error::Pixels));
    assert_eq!(encode(&image[1..], 4, 4, CHOSEN), Err(Error::Pixels));
    assert_eq!(encode(&[], 0, 0, CHOSEN), Err(Error::Size));
    let long = vec![255; 65_536 * CHANNELS];
    assert_eq!(encode(&long, 65_536, 1, CHOSEN), Err(Error::Size));
    assert_eq!(Error::Pixels.to_string(), "the bytes are not those of an image of that size");
    assert_eq!(Error::Size.to_string(), "AVIF does not hold an image of that size");
}

/// The length and the checksum of each file.
const EXPECTED: [[(usize, u32); 2]; 6] = [
    [(335, 0xE5A6_68B8), (513, 0xB433_883E)],
    [(384, 0x1DC7_6D18), (550, 0xC2B6_C3F8)],
    [(423, 0xD963_0AC9), (577, 0xBC07_41BE)],
    [(440, 0x1DE4_B03E), (594, 0x1A7E_981F)],
    [(450, 0x97F1_263A), (615, 0xB48C_85F0)],
    [(1215, 0x3A78_8CF5), (1732, 0xF4D3_5F15)],
];
