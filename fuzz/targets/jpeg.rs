//! crates: rt-image
//! The JPEG files of a project (045 FR-003): any file gives an image of the size that it says, turned as its camera says, or
//! a problem.

use rt_image::jpeg;

/// The most pixels: a file of a few bytes may say that it has millions, which the fuzzer would only wait for.
const MOST: usize = 1 << 18;

pub fn fuzz(data: &[u8]) {
    let size = jpeg::size(data);
    let Ok(image) = jpeg::decode(data, MOST) else { return };
    assert_eq!(size, Ok((image.width(), image.height())));
    assert!(image.pixels().len() <= MOST * rt_image::CHANNELS);
}
