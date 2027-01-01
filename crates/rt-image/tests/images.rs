//! PNG, GIF and scaling. `pngsuite/` is the suite of Willem van Schaik and `vectors/` has images that Pillow wrote;
//! what each one gives comes from Pillow, and from ffmpeg for the samples of 16 bits, which Pillow cuts. The clear grey
//! of `tbbn0g04.png` comes from a decoder written for it, since Pillow compares it after scaling the samples. The other
//! sizes are those of the formula of the filter with floating point numbers, rounded once.

use std::fs;
use std::path::PathBuf;

use rt_image::{Error, Image, avif, gif, jpeg, png, resized, webp};

const MOST: usize = 1 << 20;

fn file(name: &str) -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests").join(name);
    fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// The rows of a file of expected results, each one split at its spaces.
fn expected(name: &str) -> Vec<Vec<String>> {
    let text = String::from_utf8(file(name)).expect("UTF-8");
    text.lines().map(|line| line.split(' ').map(str::to_owned).collect()).collect()
}

fn told(image: &Image) -> [String; 3] {
    let checksum = rt_hash::crc32(image.pixels());
    [image.width().to_string(), image.height().to_string(), format!("{checksum:08x}")]
}

#[test]
fn the_whole_png_suite_gives_its_pixels() {
    let rows = expected("pngsuite/expected.txt");
    assert!(rows.len() > 170, "{}", rows.len());
    for row in rows {
        let bytes = file(&format!("pngsuite/{}", row[0]));
        let found = png::decode(&bytes, MOST);
        if row[1] == "-" {
            assert!(found.is_err(), "{} is broken", row[0]);
            continue;
        }
        let image = found.unwrap_or_else(|error| panic!("{}: {error}", row[0]));
        assert_eq!(told(&image).as_slice(), &row[1..], "{}", row[0]);
        assert_eq!(png::size(&bytes), Ok((image.width(), image.height())), "{}", row[0]);
        for written in [png::encode(&image), png::encode_soon(&image)] {
            let again = png::decode(&written, MOST).expect("what is written is right");
            assert_eq!(again, image, "{}", row[0]);
        }
    }
}

#[test]
fn the_first_frame_of_a_gif_gives_its_pixels() {
    for row in expected("vectors/gif.txt") {
        let bytes = file(&format!("vectors/{}", row[0]));
        let image = gif::decode(&bytes, MOST).unwrap_or_else(|error| panic!("{}: {error}", row[0]));
        let [width, height, checksum] = told(&image);
        assert_eq!([&width, &height, &checksum], [&row[1], &row[2], &row[4]], "{}", row[0]);
        assert_eq!(gif::size(&bytes), Ok((image.width(), image.height())));
        assert_eq!(gif::is_animated(&bytes), Ok(row[3] != "1"), "{}", row[0]);
    }
}

#[test]
fn a_size_changes_as_the_formula_says() {
    let read = |name: &str| png::decode(&file(&format!("vectors/{name}.png")), MOST).expect("a right image");
    let source = read("source");
    for (width, height) in [(45, 35), (30, 70), (13, 9), (180, 100), (1, 1)] {
        let made = resized(&source, width, height);
        let expected = read(&format!("source-{width}x{height}"));
        assert_eq!((made.width(), made.height()), (width, height));
        for (own, other) in made.pixels().chunks(4).zip(expected.pixels().chunks(4)) {
            // The alpha is a byte before the colours lose it, so one that is hardly seen may be further.
            let most = if own[3] < 8 { 2 } else { 1 };
            assert!(own.iter().zip(other).all(|(a, b)| a.abs_diff(*b) <= most), "{width}x{height}: {own:?} {other:?}");
        }
    }
    assert!(resized(&source, 90, 70) == source, "another image of the same size");
    assert_eq!(resized(&source, 0, 0).pixels().len(), 4);
}

#[test]
fn a_plain_colour_stays_as_it_is() {
    let plain = Image::new(7, 5, [200, 3, 77, 255].repeat(35)).expect("a right image");
    for (width, height) in [(3, 2), (50, 41), (1, 1)] {
        let made = resized(&plain, width, height);
        assert!(made.is_opaque() && made.pixels().chunks(4).all(|pixel| pixel == [200, 3, 77, 255]));
    }
    // What is not seen has a colour that does not show.
    let half = Image::new(2, 1, vec![255, 0, 0, 255, 0, 255, 0, 0]).expect("a right image");
    assert_eq!(resized(&half, 1, 1).pixels(), [255, 0, 0, 128]);
    let clear = Image::new(2, 1, vec![9, 9, 9, 0, 9, 9, 9, 0]).expect("a right image");
    assert_eq!(resized(&clear, 1, 1).pixels(), [0; 4]);
}

#[test]
fn an_image_has_the_bytes_of_its_pixels() {
    assert!(Image::new(2, 2, vec![0; 15]).is_none());
    assert!(Image::new(0, 2, Vec::new()).is_none());
    assert!(!Image::new(1, 1, vec![0; 4]).expect("a right image").is_opaque());
}

#[test]
fn an_image_with_too_many_pixels_is_refused() {
    assert_eq!(png::decode(&file("pngsuite/basn2c08.png"), 1023), Err(Error::TooLarge));
    assert_eq!(gif::decode(&file("vectors/two.gif"), 14), Err(Error::TooLarge));
}

/// A chunk of a PNG: its name and its bytes.
type Chunk<'a> = (&'a [u8; 4], &'a [u8]);

/// The PNG with `chunks`, each with its right checksum.
fn made(chunks: &[Chunk]) -> Vec<u8> {
    let mut out = png::SIGNATURE.to_vec();
    for (name, data) in chunks {
        out.extend(u32::try_from(data.len()).expect("a short chunk").to_be_bytes());
        let whole = [name.as_slice(), data].concat();
        out.extend(&whole);
        out.extend(rt_hash::crc32(&whole).to_be_bytes());
    }
    out
}

fn header(depth: u8, colour: u8, rest: [u8; 3]) -> Vec<u8> {
    [&[0, 0, 0, 1, 0, 0, 0, 1, depth, colour][..], &rest].concat()
}

#[test]
fn a_wrong_png_says_what_is_wrong() {
    let data = |bytes: &[u8]| rt_deflate::zlib::compress(bytes, 1);
    let grey = header(8, 0, [0; 3]);
    let decode = |chunks: &[Chunk]| png::decode(&made(chunks), MOST);
    let right = decode(&[(b"IHDR", &grey), (b"teXt", b"x"), (b"IDAT", &data(&[0, 7])), (b"IEND", b"")]);
    assert_eq!(right.expect("a right image").pixels(), [7, 7, 7, 255]);
    let cases: [(&[Chunk], &str); 9] = [
        (&[(b"IDAT", b"")], "a PNG without its header"),
        (&[(b"IHDR", &header(3, 0, [0; 3]))], "a PNG with an unknown kind of colour"),
        (&[(b"IHDR", &header(8, 5, [0; 3]))], "a PNG with an unknown kind of colour"),
        (&[(b"IHDR", &header(8, 0, [1, 0, 0]))], "a PNG with a wrong header"),
        (&[(b"IHDR", &header(8, 0, [0, 0, 2]))], "a PNG with a wrong header"),
        (&[(b"IHDR", &grey), (b"ABCD", b"")], "a PNG with an unknown chunk"),
        (&[(b"IHDR", &header(8, 3, [0; 3])), (b"IEND", b"")], "a PNG without its palette"),
        (&[(b"IHDR", &grey), (b"IDAT", b"no"), (b"IEND", b"")], "a PNG whose data is not right"),
        (&[(b"IHDR", &grey), (b"IDAT", &data(&[9, 7])), (b"IEND", b"")], "a PNG with an unknown filter"),
    ];
    for (chunks, message) in cases {
        assert_eq!(decode(chunks).map_err(|error| error.to_string()), Err(message.to_owned()));
    }
    let palette = header(8, 3, [0; 3]);
    let beyond = decode(&[(b"IHDR", &palette), (b"PLTE", b"abc"), (b"IDAT", &data(&[0, 1])), (b"IEND", b"")]);
    assert_eq!(beyond, Err(Error::Invalid("a PNG with a colour that its palette has not".into())));
    assert_eq!(decode(&[(b"IHDR", &grey), (b"IDAT", &data(&[0])), (b"IEND", b"")]), Err(Error::Truncated));
    let none = [&[0; 8][..], &[8, 0, 0, 0, 0]].concat();
    assert_eq!(decode(&[(b"IHDR", &none)]), Err(Error::Invalid("an image without pixels".into())));
    assert_eq!(png::size(b"not an image"), Err(Error::Invalid("this is no PNG".into())));
}

#[test]
fn a_file_that_is_cut_or_changed_never_stops_the_program() {
    for name in ["pngsuite/basi3p04.png", "pngsuite/tbbn2c16.png"] {
        let bytes = file(name);
        for length in 0..bytes.len() {
            assert!(png::decode(&bytes[..length], MOST).is_err(), "{name} {length}");
        }
    }
    let bytes = file("vectors/interlaced.gif");
    for place in 0..bytes.len() {
        let mut other = bytes.clone();
        other[place] ^= 0x55;
        // Any answer is right; what it may not do is to panic.
        let _ = (gif::decode(&other, MOST), gif::is_animated(&other), gif::decode(&bytes[..place], MOST));
    }
}

#[test]
fn a_side_has_a_most_length() {
    let decode = |width: u32| {
        let header = [&width.to_be_bytes()[..], &[0, 0, 0, 1, 1, 0, 0, 0, 0]].concat();
        let row = vec![0; 1 + usize::try_from(width.div_ceil(8)).expect("a short row")];
        let data = rt_deflate::zlib::compress(&row, 1);
        png::decode(&made(&[(b"IHDR", &header), (b"IDAT", &data), (b"IEND", b"")]), MOST)
    };
    assert_eq!(decode(65_535).map(|image| image.width()), Ok(65_535));
    assert_eq!(decode(65_536).err(), Some(Error::TooLarge));
}

#[test]
fn a_wrong_gif_says_what_is_wrong() {
    let screen = |rest: &[u8]| [&b"GIF89a\x01\0\x01\0\0\0\0"[..], rest].concat();
    let cases: [(&[u8], &str); 5] = [
        (b";", "a GIF without frames"),
        (b"x", "a GIF with an unknown block"),
        (b",\0\0\0\0\0\0\x01\0\0\x02", "a GIF with a wrong frame"),
        (b",\0\0\0\0\x01\0\x01\0\0\x02\0", "a GIF without colours"),
        (b",\x01\0\0\0\x01\0\x01\0\x80\0\0\0\0\0\0\x02\0", "a GIF with a frame out of its screen"),
    ];
    for (rest, message) in cases {
        assert_eq!(gif::decode(&screen(rest), MOST), Err(Error::Invalid(message.into())));
    }
    // The first code after the reset has no text yet.
    let early = b",\0\0\0\0\x01\0\x01\0\x80\0\0\0\0\0\0\x02\x01\x34\0";
    assert_eq!(gif::decode(&screen(early), MOST), Err(Error::Invalid("a GIF whose data is not right".into())));
    // What is missing is the first colour.
    let short = b",\0\0\0\0\x01\0\x01\0\x80\x05\x06\x07\0\0\0\x02\0";
    assert_eq!(gif::decode(&screen(short), MOST).expect("a right image").pixels(), [5, 6, 7, 255]);
    assert_eq!(gif::size(b"GIF88a"), Err(Error::Invalid("this is no GIF".into())));
    assert_eq!(gif::size(b"GIF"), Err(Error::Truncated));
}

#[test]
fn an_error_says_what_happened() {
    let texts = [Error::Truncated, Error::TooLarge].map(|error| error.to_string());
    assert_eq!(texts, ["the file ends before the image does", "the image has too many pixels"]);
}

/// The most that a colour of `image` differs from the one of `other`, which has the same size.
fn difference(image: &Image, other: &Image) -> u8 {
    assert_eq!((image.width(), image.height()), (other.width(), other.height()));
    image.pixels().iter().zip(other.pixels()).map(|(a, b)| a.abs_diff(*b)).max().unwrap_or_default()
}

#[test]
fn a_jpeg_is_turned_as_its_exif_says() {
    for orientation in 0..10 {
        let bytes = file(&format!("vectors/turned-{orientation}.jpg"));
        let seen = png::decode(&file(&format!("vectors/turned-{orientation}.png")), MOST).expect("a PNG");
        let image = jpeg::decode(&bytes, MOST).expect("a JPEG");
        assert!(difference(&image, &seen) <= 3, "{orientation}");
        assert_eq!(jpeg::size(&bytes), Ok((seen.width(), seen.height())), "{orientation}");
    }
}

#[test]
fn an_exif_of_the_other_order_of_bytes_or_that_is_cut_is_read_too() {
    let bytes = file("vectors/turned-6.jpg");
    let start = bytes.windows(4).position(|part| part == b"MM\0*").expect("an Exif from Pillow");
    // Any byte of the Exif may be wrong: the image is there, turned or not.
    for place in start..start + 40 {
        let mut other = bytes.clone();
        other[place] = 0xff;
        let (width, height) = jpeg::size(&other).expect("a JPEG");
        assert!([(17, 29), (29, 17)].contains(&(width, height)), "{place}");
    }
    let mut little = bytes.clone();
    // A directory of one entry: the orientation 6, as a number of two bytes.
    let exif = b"II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0";
    little[start..start + exif.len()].copy_from_slice(exif);
    assert_eq!(jpeg::decode(&little, MOST), jpeg::decode(&bytes, MOST));
}

#[test]
fn a_jpeg_of_greys_and_one_of_inks_give_colours() {
    for name in ["grey", "cmyk"] {
        let bytes = file(&format!("../../rt-jpeg/tests/images/{name}.jpg"));
        let seen = png::decode(&file(&format!("../../rt-jpeg/tests/images/{name}.png")), MOST).expect("a PNG");
        assert!(difference(&jpeg::decode(&bytes, MOST).expect("a JPEG"), &seen) <= 3, "{name}");
    }
}

/// An image with every kind of edge: a slope of colours with a clear corner when `is_opaque` is false.
fn drawing(width: u32, height: u32, is_opaque: bool) -> Image {
    let pixels = (0..height).flat_map(|y| {
        (0..width).flat_map(move |x| {
            let alpha = if is_opaque || x + y > 20 { 255 } else { x * 12 };
            [x * 255 / width, y * 255 / height, 128, alpha].map(|value| value.to_le_bytes()[0])
        })
    });
    Image::new(width, height, pixels.collect()).expect("an image")
}

#[test]
fn a_webp_gives_back_what_was_written() {
    for (width, height, is_opaque) in [(90, 47, true), (90, 47, false), (33, 64, true), (1, 1, true), (17, 1, false)] {
        let image = drawing(width, height, is_opaque);
        let exact = webp::encode(&image).expect("a WebP");
        assert_eq!(webp::decode(&exact, MOST), Ok(image.clone()));
        assert_eq!(webp::size(&exact), Ok((width, height)));
        assert_eq!(webp::is_animated(&exact), Ok(false));

        let near = webp::encode_with_loss(&image, 90).expect("a WebP");
        let read = webp::decode(&near, MOST).expect("a WebP");
        assert!(difference(&read, &image) <= 24, "{width}x{height}: {}", difference(&read, &image));
        let alphas = |image: &Image| image.pixels().iter().skip(3).step_by(4).copied().collect::<Vec<u8>>();
        assert_eq!(alphas(&read), alphas(&image));
        assert!(webp::encode_with_loss(&image, 5).expect("a WebP").len() <= near.len());
        // More than the best is the best.
        assert_eq!(webp::encode_with_loss(&image, 255), webp::encode_with_loss(&image, webp::BEST));
    }
    let long = Image::new(16_385, 1, vec![9; 16_385 * 4]).expect("an image");
    assert_eq!(webp::encode(&long), Err(Error::TooLarge));
    assert_eq!(webp::encode_with_loss(&long, 50), Err(Error::TooLarge));
}

#[test]
fn a_webp_that_moves_says_so() {
    let bytes = file("../../rt-webp/tests/images/animated/random_lossy.webp");
    assert_eq!(webp::is_animated(&bytes), Ok(true));
    let (width, height) = webp::size(&bytes).expect("a WebP");
    let first = webp::decode(&bytes, MOST).expect("a WebP");
    assert_eq!((first.width(), first.height()), (width, height));
}

#[test]
fn a_file_with_too_many_pixels_or_that_is_cut_is_refused() {
    let (photo, drawn) = (file("vectors/turned-1.jpg"), webp::encode(&drawing(29, 17, true)).expect("a WebP"));
    for (decode, bytes) in [(jpeg::decode as fn(&[u8], usize) -> _, photo), (webp::decode, drawn)] {
        assert_eq!(decode(&bytes, 29 * 17 - 1), Err(Error::TooLarge));
        assert!(decode(&bytes, 29 * 17).is_ok());
        assert_eq!(decode(&bytes[..12], MOST), Err(Error::Truncated));
        assert!(matches!(decode(b"what is this file, that is no image?", MOST), Err(Error::Invalid(_))));
    }
}

#[test]
fn an_avif_says_the_size_of_its_image() {
    for (width, height) in [(1, 1), (31, 18), (200, 3)] {
        let bytes = avif::encode(&drawing(width, height, false), 60).expect("an AVIF");
        assert_eq!(avif::size(&bytes), Ok((width, height)));
        let opaque = avif::encode(&drawing(width, height, true), 60).expect("an AVIF");
        assert_eq!(avif::size(&opaque), Ok((width, height)));
        assert!(opaque.len() < bytes.len());
    }
    let long = drawing(65_536, 1, true);
    assert_eq!(avif::encode(&long, 60), Err(Error::TooLarge));
}

/// A box with `name` and what the `parts` have.
fn boxed(name: &str, parts: &[&[u8]]) -> Vec<u8> {
    let data = parts.concat();
    let size = u32::try_from(8 + data.len()).expect("a small box");
    [&size.to_be_bytes(), name.as_bytes(), &data].concat()
}

/// An AVIF of 7 by 5 with the wide numbers of its second version, whose image has the properties of `owned`.
fn wide(properties: &[&[u8]], owned: &[u8]) -> Vec<u8> {
    let count = u8::try_from(owned.len()).expect("a few properties");
    let places: Vec<u8> = owned.iter().flat_map(|place| [0x80, *place]).collect();
    let other: &[u8] = &[0, 0, 0, 9, 1, 0, 1];
    let main = [&[0, 0, 0, 3, count], &places[..]].concat();
    let shared = boxed("ipco", properties);
    let ipma = boxed("ipma", &[&[1, 0, 0, 1], &[0, 0, 0, 2], other, &main]);
    let pitm = boxed("pitm", &[&[1, 0, 0, 0], &[0, 0, 0, 3]]);
    let meta = boxed("meta", &[&[0; 4], &pitm, &boxed("iprp", &[&shared, &ipma])]);
    [boxed("ftyp", &[b"avif"]), meta].concat()
}

#[test]
fn an_avif_that_is_turned_changes_its_sides() {
    let size = boxed("ispe", &[&[0; 4], &[0, 0, 0, 7], &[0, 0, 0, 5]]);
    let turn = |angle: u8| boxed("irot", &[&[angle]]);
    let shown = |angle: u8| avif::size(&wide(&[&boxed("pixi", &[]), &size, &turn(angle)], &[1, 2, 3]));
    assert_eq!([0, 1, 2, 3].map(shown), [Ok((7, 5)), Ok((5, 7)), Ok((7, 5)), Ok((5, 7))]);
    // A property that there is not says nothing.
    assert_eq!(avif::size(&wide(&[&size], &[0, 1, 9])), Ok((7, 5)));
}

#[test]
fn a_broken_avif_says_why() {
    let good = avif::encode(&drawing(9, 9, true), 50).expect("an AVIF");
    let data = good.windows(4).position(|name| name == b"mdat").expect("its data") - 4;
    for cut in 0..data {
        assert!(avif::size(&good[..cut]).is_err(), "cut at {cut}");
    }
    let size = boxed("ispe", &[&[0; 4], &[0, 0, 0, 7], &[0, 0, 0, 0]]);
    let why = |bytes: &[u8]| avif::size(bytes).expect_err("a broken file").to_string();
    assert_eq!(why(&file("vectors/turned-1.jpg")), "not an AVIF");
    assert_eq!(why(&wide(&[&size], &[1])), "an image without pixels");
    assert_eq!(why(&wide(&[&size], &[2])), "an AVIF without a size");
    assert_eq!(why(&boxed("ftyp", &[])), "an AVIF without one of its boxes");
    let ftyp = boxed("ftyp", &[]);
    assert_eq!(why(&[&ftyp, &[0, 0, 0, 7][..], b"meta"].concat()), "a box smaller than its header");
    assert_eq!(why(&[&ftyp, &[0, 0, 0, 1][..], b"meta", &[0; 8]].concat()), "a box smaller than its header");
    // A box of 16 bytes of header, and one that goes on to the end.
    let meta = good.windows(4).position(|name| name == b"meta").expect("its boxes") - 4;
    let inner = &good[meta + 8..data];
    let long = u64::try_from(inner.len() + 16).expect("a length").to_be_bytes();
    assert_eq!(avif::size(&[&ftyp, &[0, 0, 0, 1][..], b"meta", &long, inner].concat()), Ok((9, 9)));
    assert_eq!(avif::size(&[&ftyp, &[0; 4][..], b"meta", inner].concat()), Ok((9, 9)));
}

/// The sizes of some drawings, and the greatest difference that `cjpeg -dct float` and `djpeg` of libjpeg-turbo 3.2.0
/// leave in each one with the qualities of [`QUALITIES`], the last two with a colour for four pixels.
const LEFT_BY_LIBJPEG: [((u32, u32), [u8; 4]); 5] = [
    ((90, 47), [3, 4, 8, 24]),
    ((33, 64), [3, 4, 9, 16]),
    ((8, 8), [2, 5, 30, 50]),
    ((17, 1), [1, 3, 9, 21]),
    ((1, 1), [1, 1, 1, 0]),
];
const QUALITIES: [u8; 4] = [jpeg::BEST, 90, 80, 20];

#[test]
fn a_jpeg_looks_like_what_was_written() {
    // Two decoders may round each colour in another way.
    const ROUNDING: u8 = 2;
    for ((width, height), left) in LEFT_BY_LIBJPEG {
        let image = drawing(width, height, true);
        let mut before = usize::MAX;
        for (quality, most) in QUALITIES.into_iter().zip(left) {
            let file = jpeg::encode(&image, quality).expect("a JPEG");
            assert_eq!(jpeg::size(&file), Ok((width, height)));
            let read = jpeg::decode(&file, MOST).expect("a JPEG");
            let found = difference(&read, &image);
            assert!(found <= most + ROUNDING, "{width}x{height} with {quality}: {found}");
            // Below 90 four pixels share a colour, and an image of 8 by 8 fills a place of 16 by 16.
            let is_same_kind = quality != 80;
            assert!(!is_same_kind || file.len() <= before, "{width}x{height} with {quality}: {}", file.len());
            before = file.len();
        }
    }
    let long = Image::new(65_536, 1, vec![9; 65_536 * 4]).expect("an image");
    assert_eq!(jpeg::encode(&long, 80), Err(Error::TooLarge));
}

#[test]
fn what_is_clear_is_white_in_a_jpeg() {
    let clear = Image::new(8, 8, [10, 20, 30, 0].repeat(64)).expect("an image");
    let half = Image::new(8, 8, [0, 0, 0, 128].repeat(64)).expect("an image");
    let first = |image: &Image| {
        let read = jpeg::decode(&jpeg::encode(image, jpeg::BEST).expect("a JPEG"), MOST).expect("a JPEG");
        read.pixels()[0]
    };
    assert_eq!((first(&clear), first(&half)), (255, 127));
}

/// The number of the filter of each row of a PNG with three bytes for a pixel.
fn filters(png: &[u8], width: usize) -> Vec<u8> {
    let length = u32::from_be_bytes(png[33..37].try_into().expect("four bytes"));
    let data = &png[41..41 + usize::try_from(length).expect("a length")];
    let (rows, _) = rt_deflate::zlib::decompress(data).expect("the rows");
    rows.chunks(width * 3 + 1).map(|row| row[0]).collect()
}

#[test]
fn a_png_that_somebody_waits_for_has_filters_only_when_they_make_it_smaller() {
    let slope = drawing(200, 100, true);
    assert!(filters(&png::encode_soon(&slope), 200).iter().any(|filter| *filter != 0));
    // Each row is the one above moved to a side: a filter breaks what repeats.
    let noise = |at: u32| at.wrapping_mul(0x9E37_79B1).rotate_left(11).to_le_bytes();
    let moved = (0..100 * 200).flat_map(|at| {
        let [red, green, blue, _] = noise((at % 200 + at / 200 * 37) % 200);
        [red, green, blue, 255]
    });
    let repeated = Image::new(200, 100, moved.collect()).expect("an image");
    let soon = png::encode_soon(&repeated);
    assert!(png::decode(&soon, MOST).as_ref() == Ok(&repeated), "another image is read");
    assert!(filters(&soon, 200).iter().all(|filter| *filter == 0));
}
