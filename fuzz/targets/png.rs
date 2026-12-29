//! crates: rt-image
//! The PNG files of a project (045 FR-003): any file gives an image of the size that it says or a problem, and an image is
//! the same after it is written.

use rt_image::png;

/// The most pixels: a file of a few bytes may say that it has millions, which the fuzzer would only wait for.
const MOST: usize = 1 << 18;

pub fn fuzz(data: &[u8]) {
    let size = png::size(data);
    let Ok(image) = png::decode(data, MOST) else { return };
    assert_eq!(size, Ok((image.width(), image.height())));
    assert!(image.pixels().len() <= MOST * rt_image::CHANNELS);
    assert_eq!(png::decode(&png::encode(&image), MOST), Ok(image));
}
