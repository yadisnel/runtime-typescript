//! The format and the size of the images inside a drawing.

use rt_image::{gif, jpeg, png, webp};

/// The formats that a drawing may have inside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// GIF.
    Gif,
    /// JPEG.
    Jpeg,
    /// PNG.
    Png,
    /// WebP.
    Webp,
}

/// The format of `file` by its first bytes.
pub fn kind(file: &[u8]) -> Option<Kind> {
    if file.starts_with(&png::SIGNATURE) {
        return Some(Kind::Png);
    }
    if file.starts_with(&[0xff, 0xd8, 0xff]) {
        return Some(Kind::Jpeg);
    }
    if gif::SIGNATURES.iter().any(|signature| file.starts_with(signature)) {
        return Some(Kind::Gif);
    }
    (file.starts_with(b"RIFF") && file.get(8..12) == Some(b"WEBP")).then_some(Kind::Webp)
}

/// The width and the height of `file`.
pub fn size(file: &[u8]) -> Option<(u32, u32)> {
    let read = match kind(file)? {
        Kind::Gif => gif::size(file),
        Kind::Jpeg => jpeg::size(file),
        Kind::Png => png::size(file),
        Kind::Webp => webp::size(file),
    };
    read.ok()
}

#[cfg(test)]
mod tests {
    use rt_image::Image;

    use super::*;

    #[test]
    fn the_format_and_the_size_of_each_file() {
        let image = Image::new(3, 2, vec![255; 24]).unwrap();
        let files = [
            (png::encode(&image), Kind::Png),
            (jpeg::encode(&image, 90).unwrap(), Kind::Jpeg),
            (webp::encode(&image).unwrap(), Kind::Webp),
        ];
        for (file, expected) in files {
            assert_eq!((kind(&file), size(&file)), (Some(expected), Some((3, 2))));
        }
        assert_eq!(kind(b"GIF89a"), Some(Kind::Gif));
    }

    #[test]
    fn a_file_of_another_format_has_no_size() {
        assert_eq!((kind(b"<svg/>"), size(b"<svg/>")), (None, None));
        assert_eq!(size(b"GIF89a"), None);
    }
}
