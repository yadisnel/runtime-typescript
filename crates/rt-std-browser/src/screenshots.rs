//! The screenshots that a test expects (055 FR-013): each one is a PNG in `__snapshots__/`, which `rt test -u` writes again.

use std::path::Path;
use std::{fs, io};

use rt_image::{Image, png};

use crate::diff::{self, Difference};

/// The most pixels of a screenshot: a page as wide as a big screen and very long.
const MOST: usize = 1 << 28;

/// What the comparison of a screenshot does to its file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// It is the same one.
    None,
    /// There was no image.
    Added,
    /// There was another one, and `-u` asks for this one.
    Updated,
}

/// A screenshot that is not the one that is kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Other {
    /// What a person reads.
    pub text: String,
    /// A PNG with the pixels that are different, when the two have the same size.
    pub difference: Option<Vec<u8>>,
}

/// Compares `taken`, a PNG, with the image in `path`, and writes it when there is none or `update` asks for it. Up to
/// `ratio` of the pixels may be different.
///
/// # Errors
///
/// That it is another one, or what is wrong with the file.
pub fn compared(path: &Path, taken: &[u8], ratio: f64, update: bool) -> Result<Change, Other> {
    let wrong = |text: String| Other { text, difference: None };
    let write = |change: Change| {
        path.parent().map_or(Ok(()), fs::create_dir_all).and_then(|()| fs::write(path, taken)).map(|()| change)
    };
    let written = |result: io::Result<Change>| {
        result.map_err(|error| wrong(format!("cannot write `{}`: {error}", path.display())))
    };
    let kept = match fs::read(path) {
        Ok(kept) => kept,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return written(write(Change::Added)),
        Err(error) => return Err(wrong(format!("cannot read `{}`: {error}", path.display()))),
    };
    if kept == taken {
        return Ok(Change::None);
    }
    let read = |bytes: &[u8], what: &str| png::decode(bytes, MOST).map_err(|error| wrong(format!("{what}: {error}")));
    let after = read(taken, "the screenshot is no PNG")?;
    let before = read(&kept, &format!("`{}` is no PNG", path.display()));
    let (text, difference) = match before {
        Ok(before) => match difference(&before, &after) {
            Some(found) if found.count == 0 || found.ratio() <= ratio => return Ok(Change::None),
            Some(found) => {
                let text = format!("{} pixels of {} are different", found.count, found.pixels.len() / 4);
                (text, Image::new(before.width(), before.height(), found.pixels).map(|image| png::encode(&image)))
            }
            None => {
                let [before, after] = [&before, &after].map(|image| format!("{}×{}", image.width(), image.height()));
                (format!("it is {after} pixels, and the one that is kept is {before}"), None)
            }
        },
        Err(_) if update => return written(write(Change::Updated)),
        Err(error) => return Err(error),
    };
    if update { written(write(Change::Updated)) } else { Err(Other { text, difference }) }
}

fn difference(before: &Image, after: &Image) -> Option<Difference> {
    let of = |image| -> Option<diff::Image<'_>> {
        let image: &Image = image;
        diff::Image::new(usize::try_from(image.width()).ok()?, usize::try_from(image.height()).ok()?, image.pixels())
    };
    diff::compare(&of(before)?, &of(after)?)
}

#[cfg(test)]
mod tests {
    use std::{env, fs, process};

    use rt_image::{Image, png};

    use super::{Change, compared};

    fn picture(width: u32, dark: usize) -> Vec<u8> {
        let pixels =
            (0..width as usize * 10).flat_map(|at| if at < dark { [0, 0, 0, 255] } else { [255; 4] }).collect();
        png::encode(&Image::new(width, 10, pixels).expect("an image"))
    }

    #[test]
    fn a_screenshot_is_kept_compared_and_written_again() {
        let folder = env::temp_dir().join(format!("rt-screenshots-{}", process::id()));
        let path = folder.join("__snapshots__/home.png");
        let (white, block) = (picture(10, 0), picture(10, 50));
        assert_eq!(compared(&path, &white, 0.0, false), Ok(Change::Added));
        assert_eq!(compared(&path, &white, 0.0, false), Ok(Change::None));
        let other = compared(&path, &block, 0.1, false).expect_err("another one");
        assert_eq!(other.text, "50 pixels of 100 are different");
        assert!(png::decode(&other.difference.expect("an image"), 100).is_ok());
        assert_eq!(compared(&path, &block, 0.5, false), Ok(Change::None));
        let wide = compared(&path, &picture(20, 0), 1.0, false).expect_err("another size");
        assert_eq!(
            (wide.text.as_str(), wide.difference),
            ("it is 20×10 pixels, and the one that is kept is 10×10", None)
        );
        assert_eq!(compared(&path, &block, 0.0, true), Ok(Change::Updated));
        assert_eq!(fs::read(&path).expect("the image"), block);
        fs::write(&path, "text").expect("written");
        assert!(compared(&path, &white, 0.0, false).expect_err("no image").text.contains("is no PNG"));
        assert_eq!(compared(&path, &white, 0.0, true), Ok(Change::Updated));
        assert!(
            compared(&path, b"text", 0.0, true).expect_err("no image").text.starts_with("the screenshot is no PNG")
        );
        fs::remove_dir_all(folder).expect("removed");
    }
}
