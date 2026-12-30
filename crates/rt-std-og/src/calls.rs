//! The operation of `ImageResponse` (010 `contracts/api-rt-abi-calls.md`), which `std/ui/social.ts` asks for.

use std::sync::OnceLock;

use rt_abi::calls::{Answer, Arguments, Asked, AtEnd, Ended, Module};
use rt_raster::ttf::Face;
use rt_std_encoding::base64;

use crate::error::Error;
use crate::html::element;
use crate::{Font, Options, render};

/// The module that `rt_social_module` gives.
pub static MODULE: Module = Module { start, now, stop: || {}, at_end: AtEnd::stops };

/// Gives the bytes of a file of the program by its address, as `/_a/logo-4f2a.png`.
pub type Files = fn(&str) -> Option<Vec<u8>>;

static FILES: OnceLock<Files> = OnceLock::new();

/// Sets where the files of the program are read, before the cores start. The first one stays.
pub fn set_files(files: Files) {
    let _ = FILES.set(files);
}

/// The only operation: it takes the width and the height; and the HTML, and the family and the address of each font. It
/// gives a PNG and its length.
const DRAW: i64 = 0;

fn failed(message: String) -> Answer {
    Answer::of_texts(vec![message])
}

fn file(address: &str) -> Option<Vec<u8>> {
    if let Some(data) = address.strip_prefix("data:") {
        let (kind, data) = data.split_once(',')?;
        let options = base64::Options { url: false, strict: false };
        return kind.ends_with(";base64").then(|| base64::decode(data.as_bytes(), options).ok())?;
    }
    FILES.get().and_then(|files| files(address))
}

/// The family of a font and its file, without the compression of the web.
fn font(family: &str, address: &str) -> Result<Vec<u8>, Error> {
    let broken = || Error::Font(family.to_owned());
    let font = rt_font::Font::read(&file(address).ok_or_else(broken)?).map_err(|_| broken())?;
    Ok(font.sfnt())
}

fn drawn(mut given: Arguments) -> Result<Vec<u8>, Error> {
    let (width, height) = (given.given().unwrap_or_default(), given.given().unwrap_or_default());
    let html = given.text();
    let named = given.texts();
    let (named, _) = named.as_chunks::<2>();
    let files: Vec<Vec<u8>> = named.iter().map(|[family, address]| font(family, address)).collect::<Result<_, _>>()?;
    let of_file = |([family, _], data): (&'_ [String; 2], &'_ Vec<u8>)| {
        Face::parse(data, 0).map(|face| (face.weight().to_number(), face.is_italic())).map_err(|_| family.clone())
    };
    let mut fonts = Vec::new();
    for (own, data) in named.iter().zip(&files) {
        let (weight, is_italic) = of_file((own, data)).map_err(Error::Font)?;
        fonts.push(Font { family: &own[0], weight, is_italic, data });
    }
    render(&element(&html, &file)?, &Options { width, height, fonts: &fonts })
}

fn start(asked: Asked) {
    rt_std_net::link::answer(asked.id, serve(asked));
}

/// Draws an image, in the blocking pool when this is a core.
///
/// # Errors
///
/// What is wrong with the image.
pub async fn serve(asked: Asked) -> Ended {
    if asked.operation != DRAW {
        return Err(failed("there is no such operation".to_owned()));
    }
    let made = away(move || drawn(asked.arguments())).await?;
    made.map(Answer::of_bytes).map_err(|error| failed(error.to_string()))
}

/// Runs `f` where it keeps no core.
async fn away<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, Answer> {
    #[cfg(target_os = "linux")]
    if rt_std_net::link::has_core() {
        return rt_runtime::spawn_blocking(f).await.map_err(|error| failed(error.to_string()));
    }
    std::future::ready(Ok(f())).await
}

fn now(_: Asked) -> Ended {
    Err(failed("an image is not drawn at once".to_owned()))
}
