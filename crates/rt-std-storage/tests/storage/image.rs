//! The images: what each fit gives, the formats and the files that are refused.

use rt_image::{Image, png};
use rt_std_storage::image::{Error, Fit, Format, MOST_PIXELS, Options, probe, transform};

const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];
const CLEAR: [u8; 4] = [0; 4];

/// A PNG whose rows are given by the first and the last halves of their pixels.
fn halves(width: u32, height: u32) -> Vec<u8> {
    let pixels = (0..height).flat_map(|_| (0..width).flat_map(|x| if x * 2 < width { RED } else { BLUE }));
    png::encode(&Image::new(width, height, pixels.collect()).expect("an image"))
}

fn made(file: &[u8], options: &Options) -> Image {
    let out = transform(file, options, MOST_PIXELS).expect("an image");
    png::decode(&out, MOST_PIXELS).expect("a PNG")
}

fn pixel(image: &Image, x: u32, y: u32) -> [u8; 4] {
    let at = usize::try_from(y * image.width() + x).expect("a place") * 4;
    *image.pixels()[at..].first_chunk().expect("a pixel")
}

fn size(image: &Image) -> (u32, u32) {
    (image.width(), image.height())
}

#[test]
fn a_side_that_is_not_given_follows_the_other_one() {
    let file = halves(40, 20);
    let sides = |width, height| size(&made(&file, &Options { width, height, ..Options::default() }));
    assert_eq!(sides(None, None), (40, 20));
    assert_eq!(sides(Some(10), None), (10, 5));
    assert_eq!(sides(None, Some(10)), (20, 10));
    assert_eq!(sides(Some(80), None), (80, 40));
    assert_eq!(sides(Some(1), None), (1, 1));
}

#[test]
fn each_fit_fills_the_place_in_its_way() {
    let file = halves(40, 20);
    let options = |fit| Options { width: Some(20), height: Some(20), fit, ..Options::default() };
    let cover = made(&file, &options(Fit::Cover));
    assert_eq!((size(&cover), pixel(&cover, 0, 0), pixel(&cover, 19, 19)), ((20, 20), RED, BLUE));
    let contain = made(&file, &options(Fit::Contain));
    assert_eq!((size(&contain), pixel(&contain, 0, 0), pixel(&contain, 0, 10)), ((20, 20), CLEAR, RED));
    assert_eq!((pixel(&contain, 19, 14), pixel(&contain, 19, 15)), (BLUE, CLEAR));
    let inside = made(&file, &options(Fit::Inside));
    assert_eq!((size(&inside), pixel(&inside, 0, 0), pixel(&inside, 19, 9)), ((20, 10), RED, BLUE));
    let tall = Options { width: Some(5), height: Some(50), fit: Fit::Inside, ..Options::default() };
    assert_eq!(size(&made(&file, &tall)), (5, 3));
}

#[test]
fn a_file_is_written_in_each_format() {
    let file = halves(24, 16);
    assert_eq!(probe(&file), Some((Format::Png, 24, 16)));
    for format in Format::WRITTEN {
        let options = Options { width: Some(12), format: Some(format), quality: Some(60), ..Options::default() };
        let out = transform(&file, &options, MOST_PIXELS).expect("an image");
        assert_eq!(probe(&out), Some((format, 12, 8)), "{}", format.name());
        // Without a format it stays as it is, and an AVIF is not read.
        let again = transform(&out, &Options::default(), MOST_PIXELS);
        match format {
            Format::Avif => assert_eq!(again, Err(Error::Input)),
            _ => assert_eq!(probe(&again.expect("an image")), Some((format, 12, 8)), "{}", format.name()),
        }
    }
    let gif = include_bytes!("dot.gif");
    assert_eq!(probe(gif), Some((Format::Gif, 1, 1)));
    let out = transform(gif, &Options::default(), MOST_PIXELS).expect("an image");
    assert_eq!(probe(&out), Some((Format::Png, 1, 1)));
}

#[test]
fn a_side_of_the_result_has_a_most_length() {
    let file = halves(4, 1);
    let options = |width| Options { width: Some(width), height: Some(1), ..Options::default() };
    assert_eq!(size(&made(&file, &options(65_535))), (65_535, 1));
    assert_eq!(transform(&file, &options(65_536), MOST_PIXELS), Err(Error::TooLarge));
}

#[test]
fn what_is_no_image_or_is_too_large_is_refused() {
    let file = halves(40, 20);
    let refused = |options: &Options, most| transform(&file, options, most).expect_err("an error");
    let usual = Options::default();
    assert_eq!(refused(&usual, 799), Error::TooLarge);
    assert_eq!(refused(&Options { width: Some(41), ..usual }, 800), Error::TooLarge);
    assert_eq!(refused(&Options { width: Some(u32::MAX), ..usual }, MOST_PIXELS), Error::TooLarge);
    assert_eq!(refused(&Options { width: Some(0), ..usual }, MOST_PIXELS), Error::Options);
    assert_eq!(refused(&Options { height: Some(0), ..usual }, MOST_PIXELS), Error::Options);
    for quality in [0, 101] {
        assert_eq!(refused(&Options { quality: Some(quality), ..usual }, MOST_PIXELS), Error::Options);
    }
    let long = Options { width: Some(70_000), height: Some(1), format: Some(Format::Jpeg), ..usual };
    assert_eq!(refused(&long, MOST_PIXELS), Error::TooLarge);
    for wrong in [&b""[..], b"<svg/>", &file[..30], b"RIFF\0\0\0\0WAVE"] {
        assert_eq!(transform(wrong, &usual, MOST_PIXELS), Err(Error::Input));
    }
    assert_eq!(probe(b"\0\0\0\x18ftypavif"), None);
    // An AVIF may be first an image of its family.
    assert_eq!(Format::of(b"\0\0\0\x18ftypmif1\0\0\0\0mif1avif"), Some(Format::Avif));
    for other in [&b"\0\0\0\x14ftypmif1\0\0\0\0heicavif"[..], b"\0\0\0\x10ftypmif1avif", b"\0\0\0\x18skipavif"] {
        assert_eq!(Format::of(other), None);
    }
    for error in [Error::Input, Error::TooLarge, Error::Options] {
        assert!(!error.to_string().is_empty());
    }
}

#[test]
fn a_thin_image_fills_a_place_without_its_whole_size() {
    let file = halves(20_000, 1);
    let options = Options { width: Some(100), height: Some(100), ..Options::default() };
    assert_eq!(size(&made(&file, &options)), (100, 100));
}
