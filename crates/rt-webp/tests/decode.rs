//! The decoder against libwebp: `reference.txt` has the size, the channels and the CRC-32 of the pixels that its tools
//! give for each file of `images/` (`CREDITS.md`).

use std::fs;
use std::io::Cursor;
use std::path::Path;

use rt_webp::{DecodingError, UpsamplingMethod, WebPDecodeOptions, WebPDecoder};

fn read(name: &str) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join(name);
    fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn file(name: &str) -> Vec<u8> {
    read(&format!("images/{name}.webp"))
}

fn told(decoder: &WebPDecoder<Cursor<Vec<u8>>>, pixels: &[u8]) -> String {
    let (width, height) = decoder.dimensions();
    let channels = if decoder.has_alpha() { 4 } else { 3 };
    format!("{width} {height} {channels} {:08x}", rt_hash::crc32(pixels))
}

#[test]
fn every_image_gives_the_pixels_of_libwebp() {
    let reference = String::from_utf8(read("reference.txt")).unwrap();
    let mut lines = reference.lines().peekable();
    let mut count = 0;
    while let Some(line) = lines.next() {
        let (name, expected) = line.split_once(' ').unwrap();
        let mut options = WebPDecodeOptions::default();
        let folder = name.split_once('/').unwrap().0;
        if folder.ends_with("_nofancy") {
            options.lossy_upsampling = UpsamplingMethod::Simple;
        }
        // The frames of an animation have a line each, which ends in its number.
        let (still, _) = name.rsplit_once('-').unwrap_or((name, ""));
        let path = if folder == "animated" { still } else { name }.replace("_nofancy", "");
        let mut decoder = WebPDecoder::new_with_options(Cursor::new(file(&path)), options).unwrap();
        let mut pixels = vec![0; decoder.output_buffer_size().unwrap()];
        decoder.read_image(&mut pixels).unwrap();
        assert_eq!(told(&decoder, &pixels), expected, "{name}");
        count += 1;
        if !decoder.is_animated() {
            continue;
        }
        decoder.reset_animation();
        decoder.read_frame(&mut pixels).unwrap();
        assert_eq!(told(&decoder, &pixels), expected, "{name}");
        for _ in 1..decoder.num_frames() {
            let (name, expected) = lines.next().unwrap().split_once(' ').unwrap();
            decoder.read_frame(&mut pixels).unwrap();
            assert_eq!(told(&decoder, &pixels), expected, "{name}");
            count += 1;
        }
    }
    assert_eq!(count, reference.lines().count());
    assert!(count >= 45);
}

// Builds a minimal RIFF WebP containing only a VP8L header (no image data).
// This is enough to test dimension parsing without needing valid pixel data.
fn vp8l_dimensions_only_webp(width_minus_one: u32, height_minus_one: u32) -> Vec<u8> {
    let packed = (width_minus_one & 0x3FFF) | ((height_minus_one & 0x3FFF) << 14);
    let packed_le = packed.to_le_bytes();
    // VP8L payload: 1-byte signature + 4-byte packed header = 5 bytes
    let payload: [u8; 5] = [0x2F, packed_le[0], packed_le[1], packed_le[2], packed_le[3]];
    let chunk_size: u32 = payload.len() as u32;
    // RIFF file_size = "WEBP"(4) + "VP8L"(4) + size_field(4) + payload(5) + padding(1) = 18
    let riff_size: u32 = 4 + 4 + 4 + chunk_size + (chunk_size % 2);
    [
        b"RIFF".as_slice(),
        &riff_size.to_le_bytes(),
        b"WEBP",
        b"VP8L",
        &chunk_size.to_le_bytes(),
        &payload,
        &[0x00], // padding byte (chunk_size=5 is odd)
    ]
    .concat()
}

#[test]
fn test_vp8l_max_width_dimensions() {
    // Regression test: VP8L encodes (width - 1) in bits 0-13 and (height - 1) in bits 14-27.
    // The buggy formula `(1 + header) & 0x3FFF` returns 0 instead of 16384 when the encoded
    // value is 0x3FFF, because adding 1 carries into bit 14 before the mask is applied.
    // The correct formula is `(header & 0x3FFF) + 1`.
    let data = vp8l_dimensions_only_webp(16383, 0);
    let decoder = rt_webp::WebPDecoder::new(Cursor::new(data)).unwrap();
    assert_eq!(decoder.dimensions(), (16384, 1));
}

#[test]
fn test_vp8l_max_height_dimensions() {
    let data = vp8l_dimensions_only_webp(0, 16383);
    let decoder = rt_webp::WebPDecoder::new(Cursor::new(data)).unwrap();
    assert_eq!(decoder.dimensions(), (1, 16384));
}

#[test]
fn test_vp8l_max_width_and_height_dimensions() {
    let data = vp8l_dimensions_only_webp(16383, 16383);
    let decoder = rt_webp::WebPDecoder::new(Cursor::new(data)).unwrap();
    assert_eq!(decoder.dimensions(), (16384, 16384));
}

/// Regression test: `reset_animation` must restore the canvas to its initial
/// state. Frame 1 must not be composited on top of whatever the last decoded
/// frame left behind.
///
/// All three frames in the test image are disposed to none and not blended, so
/// the final canvas holds red, green and blue. After resetting, decoding frame 1
/// again must yield only red; previously the green pixels from frame 2 survived.
#[test]
fn reset_animation_restores_initial_canvas() {
    let contents = file("animated/reset_animation");
    let mut decoder = rt_webp::WebPDecoder::new(Cursor::new(contents)).unwrap();

    let (width, height) = decoder.dimensions();
    let bytes_per_pixel = if decoder.has_alpha() { 4 } else { 3 };
    let mut frame = vec![0; (width * height) as usize * bytes_per_pixel];

    decoder.read_frame(&mut frame).unwrap();
    let first_frame = frame.clone();
    for _ in 1..decoder.num_frames() {
        decoder.read_frame(&mut frame).unwrap();
    }

    decoder.reset_animation();
    decoder.read_frame(&mut frame).unwrap();

    assert_eq!(frame, first_frame, "frame 1 after reset_animation differs from the first decode");
}

/// A copy of `file` with the `bytes` after the first `mark`, `skip` bytes further.
fn changed(file: &[u8], mark: &[u8], skip: usize, bytes: &[u8]) -> Vec<u8> {
    let at = file.windows(mark.len()).position(|part| part == mark).unwrap() + mark.len() + skip;
    [&file[..at], bytes, &file[at + bytes.len()..]].concat()
}

#[test]
fn a_frame_of_another_size_than_its_container_says_is_refused() {
    // The size of a frame of VP8 follows its mark, and the one of its container, the canvas, the flags of `VP8X`.
    let wide = 4000_u16.to_le_bytes();
    let alpha = changed(&file("own/alpha-packed"), &[0x9d, 0x01, 0x2a], 0, &wide);
    let animated = changed(&file("animated/random_lossy"), &[0x9d, 0x01, 0x2a], 0, &wide);
    for bytes in [alpha, animated] {
        let mut decoder = WebPDecoder::new(Cursor::new(bytes)).unwrap();
        let mut pixels = vec![0; decoder.output_buffer_size().unwrap()];
        let error = decoder.read_image(&mut pixels).unwrap_err();
        assert!(matches!(error, DecodingError::InconsistentImageSizes), "{error}");
    }
}

#[test]
fn a_file_that_is_cut_or_changed_never_stops_the_program() {
    let names = [
        "own/alpha-packed",
        "own/lossless-few",
        "own/lossless-narrow",
        "own/lossy-narrow",
        "own/lossy-q5",
        "own/lossy-segments",
        "animated/random_lossless",
        "animated/random_lossy",
    ];
    let checks = names.map(|name| std::thread::spawn(move || damage(&file(name))));
    for check in checks {
        check.join().unwrap();
    }
}

/// Reads `file` cut at up to 400 places and with a byte changed at each of them, half of them in its first bytes, where the
/// headers are. Any answer is right; what it may not do is to panic.
fn damage(file: &[u8]) {
    let step = (file.len() / 200).max(1);
    for place in (0..file.len().min(200)).chain((200..file.len()).step_by(step)) {
        read_all(file[..place].to_vec());
        for bits in [0x01, 0x80, 0xff] {
            let mut other = file.to_vec();
            other[place] ^= bits;
            read_all(other);
        }
    }
}

fn read_all(file: Vec<u8>) {
    let Ok(mut decoder) = WebPDecoder::new(Cursor::new(file)) else { return };
    let Some(size) = decoder.output_buffer_size().filter(|size| *size < 1 << 22) else { return };
    let mut pixels = vec![0; size];
    if decoder.read_image(&mut pixels).is_ok() && decoder.is_animated() {
        for _ in 0..decoder.num_frames().min(4) {
            if decoder.read_frame(&mut pixels).is_err() {
                return;
            }
        }
    }
}
