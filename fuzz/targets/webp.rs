//! crates: rt-image
//! The WebP files of a project (045 FR-003): any file gives an image of the size that it says or a problem, and an image is
//! the same after it is written without loss.

use rt_image::webp;

/// The most pixels: a file of a few bytes may say that it has millions, which the fuzzer would only wait for.
const MOST: usize = 1 << 18;

pub fn fuzz(data: &[u8]) {
    let size = webp::size(data);
    let _ = webp::is_animated(data);
    let Ok(image) = webp::decode(data, MOST) else { return };
    assert_eq!(size, Ok((image.width(), image.height())));
    assert!(image.pixels().len() <= MOST * rt_image::CHANNELS);
    let again = webp::encode(&image).expect("an image that was read is small enough");
    assert_eq!(webp::decode(&again, MOST), Ok(image));
}
