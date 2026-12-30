//! The shells of the pages with holes: a request gets the bytes that the build compressed, and an encoder
//! goes on with them for what the program sends after.

use std::rc::Rc;

use rt_std_assets::embedded::Content;
use rt_std_assets::pages::Page;
use rt_std_assets::serve::form;
use rt_std_web::compress::Format;

use crate::compress;

/// The page whose shell a request has got, among what the request keeps: its policy has the sources of the shell.
#[derive(Debug)]
pub struct Shell(pub Rc<Page>);

/// How a shell goes to its client.
#[derive(Debug, PartialEq, Eq)]
pub struct Open {
    /// Its bytes.
    pub bytes: Vec<u8>,
    /// The coding of the whole answer.
    pub encoding: Option<&'static str>,
    /// The number of the encoder of the rest, or 0 for an answer without a coding.
    pub encoder: i64,
}

/// The shell of `page` for a client that sent `headers`.
#[must_use]
pub fn open(page: &Page, headers: &[(String, String)]) -> Open {
    let asset = page.asset();
    let form = form(&asset, headers);
    let format = match form.encoding {
        Some("br") => Some(Format::Brotli),
        Some("gzip") => Some(Format::Gzip),
        _ => None,
    };
    let encoder = format.and_then(|format| compress::follow(format, &page.plain));
    match (form.content, encoder) {
        (Content::Held(bytes), Some(encoder)) => Open { bytes: bytes.to_vec(), encoding: form.encoding, encoder },
        _ => Open { bytes: page.plain.to_vec(), encoding: None, encoder: 0 },
    }
}
