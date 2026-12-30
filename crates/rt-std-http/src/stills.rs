//! The pages that the build made: those of the section `.rt_pages`, and those that each core has made
//! again since. They go through the router, for the middleware of the project is around them.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::OnceLock;

use rt_http_proto::server::Response;
use rt_std_assets::embedded::Content;
use rt_std_assets::pages::{Page, signed};
use rt_std_assets::serve::form;

use crate::stored::{Selection, Stored, selection};

const OK: u16 = 200;
/// The quality of the brotli form of a page that a core makes again. Those of the build have the greatest one.
const BROTLI: u8 = 9;

/// The section of the executable.
static SECTION: OnceLock<&'static [u8]> = OnceLock::new();

thread_local! {
    /// The pages that this core has made, and those of the section that it has served.
    static PAGES: RefCell<HashMap<String, Rc<Page>>> = RefCell::default();
}

/// Says which section the program has. Only the first call counts.
pub fn set_section(section: &'static [u8]) {
    let _ = SECTION.set(section);
}

/// The page of `path` that this core serves now.
#[must_use]
pub fn current(path: &str) -> Option<Rc<Page>> {
    if let Some(page) = PAGES.with_borrow(|pages| pages.get(path).cloned()) {
        return Some(page);
    }
    // What is not found is not kept: anybody may ask for any path.
    let page = Rc::new(Page::find(SECTION.get()?, path)?);
    PAGES.with_borrow_mut(|pages| pages.insert(path.to_owned(), Rc::clone(&page)));
    Some(page)
}

/// Makes `page` the one of `path` in this core.
pub fn replace(path: String, page: Page) {
    PAGES.with_borrow_mut(|pages| pages.insert(path, Rc::new(page)));
}

/// The page `html`, whose renderer has put the nonce `mark` on what is its own, with its forms.
#[must_use]
pub fn made(html: &str, mark: &str, headers: Vec<(String, String)>) -> Page {
    Page::formed(signed(html, mark, headers), BROTLI)
}

/// Writes in `response` the form of `page` that the client of `method` and `headers` takes, or that it has it already. An
/// answer whose status the program has changed has the whole page.
pub fn write(page: &Page, response: &mut Response, (method, headers): (&str, &[(String, String)])) {
    let asset = page.asset();
    let form = form(&asset, headers);
    let Content::Held(bytes) = form.content else { return };
    let has =
        |response: &Response, wanted: &str| response.headers.iter().any(|(name, _)| name.eq_ignore_ascii_case(wanted));
    if !has(response, "etag") {
        let tag = format!("\"{}{}\"", page.info.tag, form.end.replace('.', "-"));
        response.headers.push(("etag".to_owned(), tag));
    }
    if asset.gzip.is_some() || asset.brotli.is_some() {
        response.headers.push(("vary".to_owned(), "accept-encoding".to_owned()));
    }
    let tag = response.headers.iter().find(|(name, _)| name.eq_ignore_ascii_case("etag"));
    let stored = Stored { length: bytes.len() as u64, tag: tag.map_or("", |(_, tag)| tag), modified: None };
    if response.status == OK && selection(method, headers, stored, 0) == Selection::Same {
        response.status = Selection::Same.status();
        response.headers.retain(|(name, _)| !name.eq_ignore_ascii_case("content-type"));
        return;
    }
    response.headers.extend(form.encoding.map(|encoding| ("content-encoding".to_owned(), encoding.to_owned())));
    response.body = bytes.to_vec();
}
