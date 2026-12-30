//! The pages that the build makes: the routes that ask for them, and the section with what they gave.

use std::collections::BTreeMap;

use rt_json_core::{Value, parse};
use rt_project::analysis::Analysis;
use rt_std_assets::pages::{Info, Page, signed};
use rtc_analysis::model::Node;
use rtc_assets::section::{TooLarge, pages};
use rtc_diag::Code;
use rtc_driver::PageRoute;

use crate::build::Failure;

/// The nonce that `std/ui/still.ts` gives to the renderer in a build. The text of the pages is that of the project, so
/// nobody else can write it.
const MARK: &str = "rt-build";

/// The routes of the project whose pages the build makes.
#[must_use]
pub fn routes(analysis: &Analysis) -> Vec<PageRoute> {
    let route = |still: &rtc_resolve::still::StillRoute| {
        let file = analysis.typed.iter().position(|module| *module == still.module)?;
        // The parser counts from 1.
        Some(PageRoute { number: still.number, node: Node { file, lo: still.start + 1, hi: still.end + 1 } })
    };
    analysis.stills.iter().filter_map(route).collect()
}

/// The section `.rt_pages` with the pages that the functions of the build gave as `texts`, empty without any.
///
/// # Errors
///
/// When they do not fit, or a text is not what `std/ui/still.ts` writes.
pub fn section<'t>(texts: impl Iterator<Item = &'t String>) -> Result<Vec<u8>, Failure> {
    let form = |(path, page): (String, (Info, String))| (path, Page::formed(page, rt_brotli::MAX_QUALITY));
    let all: BTreeMap<String, Page> = read(texts)?.into_iter().map(form).collect();
    if all.is_empty() {
        return Ok(Vec::new());
    }
    pages(&all).map_err(|TooLarge| {
        let message = "the pages that the build makes take more than the 4 GiB that an executable holds";
        Failure::Found(vec![Code::BuildAssetsTooLarge.diagnostic(message)])
    })
}

/// The pages that the functions of the build gave as `texts`, by their paths, with what each one says of itself.
///
/// # Errors
///
/// When a text is not what `std/ui/still.ts` writes.
pub fn read<'t>(texts: impl Iterator<Item = &'t String>) -> Result<BTreeMap<String, (Info, String)>, Failure> {
    let mut all = BTreeMap::new();
    for text in texts {
        let given = parse(text.as_bytes()).ok().and_then(|given| given.as_array()?.iter().map(page).collect());
        let given: Vec<(String, (Info, String))> =
            given.ok_or_else(|| Failure::Other("the build cannot read the pages that it made".to_owned()))?;
        all.extend(given);
    }
    Ok(all)
}

/// The path of a page and the page.
fn page(given: &Value) -> Option<(String, (Info, String))> {
    let text = |name: &str| given.get(name)?.as_str();
    let texts: Vec<&str> = given.get("headers")?.as_array()?.iter().map(Value::as_str).collect::<Option<_>>()?;
    let headers = texts.as_chunks::<2>().0.iter().map(|[name, value]| ((*name).to_owned(), (*value).to_owned()));
    let page = signed(text("html")?, MARK, headers.collect());
    Some((text("address")?.to_owned(), page))
}
