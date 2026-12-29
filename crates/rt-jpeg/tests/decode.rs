//! The decoder against libjpeg-turbo: each image of `images/` has beside it the pixels that its tools give
//! (`CREDITS.md`).

use std::fs;
use std::path::{Path, PathBuf};

use rt_jpeg::{CodingProcess, Decoder, Error, PixelFormat, UnsupportedFeature};

fn images() -> Vec<PathBuf> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/images");
    let entries = fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().path());
    let mut found: Vec<PathBuf> = entries.filter(|path| path.extension().is_some_and(|end| end == "jpg")).collect();
    found.sort();
    found
}

fn file(name: &str) -> Vec<u8> {
    fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/images").join(name)).unwrap()
}

/// The pixels as red, green and blue.
fn colours(format: PixelFormat, pixels: &[u8]) -> Vec<[u8; 3]> {
    let pixels = pixels.chunks(format.pixel_bytes());
    let mixed = |ink: u8, black: u8| (((255 - u32::from(ink)) * (255 - u32::from(black)) + 127) / 255) as u8;
    let colour = |pixel: &[u8]| match format {
        PixelFormat::L8 => [pixel[0]; 3],
        PixelFormat::RGB24 => [pixel[0], pixel[1], pixel[2]],
        PixelFormat::CMYK32 => [0, 1, 2].map(|place| mixed(pixel[place], pixel[3])),
    };
    pixels.map(colour).collect()
}

#[test]
fn every_image_gives_the_pixels_of_libjpeg() {
    let found = images();
    assert_eq!(found.len(), 16);
    for path in found {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let bytes = fs::read(&path).unwrap();
        let mut decoder = Decoder::new(&*bytes);
        let pixels = decoder.decode().unwrap_or_else(|error| panic!("{name}: {error}"));
        let info = decoder.info().unwrap();
        let expected = rt_image::png::decode(&fs::read(path.with_extension("png")).unwrap(), 1 << 20).unwrap();
        assert_eq!((u32::from(info.width), u32::from(info.height)), (expected.width(), expected.height()), "{name}");
        let is_progressive = name.contains("progressive") || name == "restart-rows.jpg";
        assert_eq!(info.coding_process == CodingProcess::DctProgressive, is_progressive, "{name}");
        let own = colours(info.pixel_format, &pixels);
        let (mut most, mut sum) = (0, 0_u64);
        for (own, other) in own.iter().zip(expected.pixels().chunks(4)) {
            for (a, b) in own.iter().zip(other) {
                most = most.max(a.abs_diff(*b));
                sum += u64::from(a.abs_diff(*b));
            }
        }
        // The two decoders round in different places of the inverse transform.
        assert!(most <= 3 && sum * 5 <= (own.len() * 3) as u64, "{name}: {most}, {sum} in all");
    }
}

#[test]
fn the_metadata_comes_before_the_pixels() {
    let bytes = file("baseline-420.jpg");
    let mut decoder = Decoder::new(&*bytes);
    assert!(decoder.info().is_none());
    decoder.read_info().unwrap();
    let info = decoder.info().unwrap();
    assert_eq!((info.width, info.height, info.pixel_format), (97, 73, PixelFormat::RGB24));
    decoder.read_info().unwrap();
    let pixels = decoder.decode().unwrap();
    assert_eq!(pixels, Decoder::new(&*bytes).decode().unwrap());

    let mut small = Decoder::new(&*bytes);
    small.set_max_decoding_buffer_size(97 * 73 * 3 - 1);
    assert_eq!(
        small.decode().unwrap_err().to_string(),
        "invalid JPEG format: size of decoded image exceeds maximum allowed size"
    );
}

#[test]
fn a_file_that_is_cut_or_changed_never_stops_the_program() {
    let names = ["baseline-420.jpg", "progressive-420.jpg", "restart.jpg", "rough.jpg"];
    let checks = names.map(|name| std::thread::spawn(move || damage(&file(name))));
    for check in checks {
        check.join().unwrap();
    }
}

fn damage(bytes: &[u8]) {
    {
        for place in 0..bytes.len() {
            // Any answer is right; what it may not do is to panic.
            let _ = Decoder::new(&bytes[..place]).decode();
            let mut other = bytes.to_vec();
            other[place] ^= 0x55;
            let mut decoder = Decoder::new(&*other);
            decoder.set_max_decoding_buffer_size(1 << 20);
            if decoder.read_info().is_ok()
                && decoder.info().is_some_and(|i| u32::from(i.width) * u32::from(i.height) < 1 << 16)
            {
                let _ = decoder.decode();
            }
        }
    }
}

#[test]
fn a_process_that_is_not_read_is_named() {
    let frame = |marker: u8, precision: u8| {
        let mut bytes = vec![0xFF, 0xD8, 0xFF, marker, 0, 11, precision, 0, 1, 0, 1, 1, 1, 0x11, 0];
        bytes.extend([0xFF, 0xD9]);
        match Decoder::new(&*bytes).decode() {
            Err(Error::Unsupported(feature)) => feature,
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(frame(0xC3, 8), UnsupportedFeature::Lossless);
    assert_eq!(frame(0xC5, 8), UnsupportedFeature::Hierarchical);
    assert_eq!(frame(0xC9, 8), UnsupportedFeature::ArithmeticEntropyCoding);
    assert_eq!(frame(0xC1, 12), UnsupportedFeature::SamplePrecision(12));
}
