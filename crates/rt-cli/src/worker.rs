//! The service worker of a site: what the build tells it to keep, before its code. The program serves it as one of the
//! pages of the build.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use rt_project::worker::SiteWorker;
use rt_std_assets::pages::{Info, signed};
use rt_std_assets::serve::FOLDER;
use rtc_assets::manifest::address;
use rtc_assets::output::Output;
use rtc_resolve::worker::{Precache, Worker};

use crate::build::Failure;
use crate::stills::MARK;

/// The pages of a build, by their paths, with what each one says of itself.
pub type Pages = BTreeMap<String, (Info, String)>;

/// The address of the worker, which `std/ui/worker.ts` answers for.
const ADDRESS: &str = "/sw.js";
const TYPE: &str = "text/javascript; charset=utf-8";
/// The files that any page may need. The images are of the pages that show them.
const OF_ALL: [&str; 4] = [".css", ".js", ".woff2", ".woff"];
/// Those whose text may name others.
const TEXTS: [&str; 2] = [".css", ".js"];
/// The bytes of the hash that tell a worker from the one before.
const VERSION: usize = 8;

/// What a worker keeps.
#[derive(Debug, Default, PartialEq, Eq)]
struct Listed {
    files: BTreeSet<String>,
    pages: BTreeSet<String>,
    offline: String,
    /// Another one when a page changes too, whose address stays as it is.
    version: String,
}

/// Adds to `pages` the service worker `worker`, which keeps files of `outputs` and some of the pages.
///
/// # Errors
///
/// When the answer with the page for a browser without a network is of one person.
pub fn add(pages: &mut Pages, worker: &SiteWorker, outputs: &[Output]) -> Result<(), Failure> {
    let listed = Listed::of(pages, worker, outputs)?;
    pages.insert(ADDRESS.to_owned(), listed.answer(&worker.code));
    Ok(())
}

/// The worker that takes away the ones of other builds, for a program that is being written: what it serves changes all the
/// time.
#[must_use]
pub fn gone(worker: &SiteWorker) -> Pages {
    BTreeMap::from([(ADDRESS.to_owned(), Listed::default().answer(&worker.code))])
}

impl Listed {
    fn of(pages: &Pages, worker: &SiteWorker, outputs: &[Output]) -> Result<Self, Failure> {
        let SiteWorker { rules: Worker { precache, offline }, files, pages: base, .. } = worker;
        let base = base.trim_end_matches('/');
        let kept = |address: &str| pages.get(address).filter(|(info, _)| is_of_all(info));
        let mut listed = Self::default();
        if *precache != Precache::Nothing {
            let names = outputs.iter().map(|output| &output.name);
            listed.files = names.filter(|name| ends_with(name, &OF_ALL)).cloned().collect();
        }
        if *precache == Precache::Pages {
            // The pages of a host start with two bars.
            let own = pages.keys().filter(|path| !path.starts_with("//") && kept(path).is_some());
            listed.pages = own.map(|path| format!("{base}{path}")).collect();
        }
        if let Some(path) = offline {
            let Some((_, html)) = kept(path) else {
                let message =
                    format!("no browser may keep the page `{path}` of `serviceWorker`: its answer is of one person");
                return Err(Failure::Other(message));
            };
            listed.offline = format!("{base}{path}");
            listed.pages.insert(listed.offline.clone());
            listed.files.extend(needed(html, outputs));
        }
        listed.files = listed.files.iter().map(|name| address(name, files)).collect();
        let content = listed.pages.iter().filter_map(|page| pages.get(page.strip_prefix(base)?));
        let all: Vec<&str> =
            listed.files.iter().map(String::as_str).chain(content.map(|(_, html)| html.as_str())).collect();
        listed.version =
            rt_blake3::hash(all.join("\n").as_bytes())[..VERSION].iter().fold(String::new(), |mut out, byte| {
                let _ = write!(out, "{byte:02x}");
                out
            });
        Ok(listed)
    }

    /// The answer with the worker, whose code is `code`.
    fn answer(&self, code: &str) -> (Info, String) {
        let Self { files, pages, offline, version } = self;
        let [files, pages] = [files, pages].map(|all| all.iter().collect::<Vec<_>>());
        let text = format!(
            "const rtSite = {{ version: {version:?}, files: {files:?}, pages: {pages:?}, offline: {offline:?} }};\n{code}"
        );
        signed(&text, MARK, vec![("content-type".to_owned(), TYPE.to_owned())])
    }
}

/// Whether the page that says `info` is the same one for everybody: a shell has holes, and a cookie is of one person.
fn is_of_all(info: &Info) -> bool {
    let is_own = |(name, value): &(String, String)| match name.as_str() {
        ":holes" | "set-cookie" => true,
        "cache-control" => value.contains("private") || value.contains("no-store"),
        _ => false,
    };
    let is_html = |(name, value): &(String, String)| name == "content-type" && value.starts_with("text/html");
    info.headers.iter().any(is_html) && !info.headers.iter().any(is_own)
}

fn ends_with(name: &str, ends: &[&str]) -> bool {
    ends.iter().any(|end| name.ends_with(end))
}

/// The names of the files that the page `html` needs, with those that its style sheets and its scripts name.
fn needed(html: &str, outputs: &[Output]) -> BTreeSet<String> {
    let mut found: BTreeSet<String> = BTreeSet::new();
    let mut pending = vec![html.to_owned()];
    while let Some(text) = pending.pop() {
        // The images are made after the pages, which already have their addresses.
        let is_of_name = |c: char| c.is_alphanumeric() || matches!(c, '.' | '-' | '_');
        let written = text.split(FOLDER).skip(1).map(|rest| rest.split(|c| !is_of_name(c)).next().unwrap_or_default());
        let known = outputs.iter().map(|output| output.name.as_str()).filter(|name| text.contains(name));
        let names: BTreeSet<String> = written.chain(known).filter(|name| !name.is_empty()).map(str::to_owned).collect();
        for name in names {
            let output = outputs.iter().find(|output| output.name == name);
            if let Some(output) = output.filter(|_| ends_with(&name, &TEXTS) && !found.contains(&name)) {
                pending.push(String::from_utf8_lossy(&output.plain).into_owned());
            }
            found.insert(name);
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    const HTML: &str = "text/html; charset=utf-8";

    fn page(html: &str, more: &[(&str, &str)]) -> (Info, String) {
        let headers = [("content-type", HTML)].iter().chain(more);
        let headers = headers.map(|(name, value)| ((*name).to_owned(), (*value).to_owned())).collect();
        (Info { headers, ..Info::default() }, html.to_owned())
    }

    fn pages() -> Pages {
        let offline = "<link rel=\"stylesheet\" href=\"/shop/_a/a.1.css\"><img src=\"/shop/_a/logo-640.2.webp\">";
        [
            ("/", page("home", &[])),
            ("/offline", page(offline, &[])),
            ("/mine", page("mine", &[("set-cookie", "id=1")])),
            ("/own", page("own", &[("cache-control", "private")])),
            ("/parts", page("parts", &[(":holes", "[]")])),
            ("//admin.example/", page("admin", &[])),
            ("/robots.txt", (Info::default(), "User-agent: *".to_owned())),
        ]
        .map(|(path, page)| (path.to_owned(), page))
        .into()
    }

    fn outputs() -> Vec<Output> {
        let output = |name: &str, text: &str| Output::named(name.to_owned(), text.as_bytes().to_vec());
        vec![
            output("a.1.css", "@font-face { src: url(/shop/_a/inter.3.woff2) }"),
            output("inter.3.woff2", "font"),
            output("likes.4.js", "import \"./rt.5.js\";"),
            output("rt.5.js", "let a"),
            output("photo.6.png", "photo"),
        ]
    }

    fn worker(precache: Precache, offline: Option<&str>) -> SiteWorker {
        let rules = Worker { precache, offline: offline.map(str::to_owned) };
        SiteWorker { rules, code: "work();".to_owned(), files: "/shop".to_owned(), pages: "/shop/".to_owned() }
    }

    /// The files and the pages that a worker keeps.
    fn listed(precache: Precache, offline: Option<&str>) -> (Vec<String>, Vec<String>, String) {
        let listed = Listed::of(&pages(), &worker(precache, offline), &outputs());
        let Listed { files, pages, offline, .. } = listed.unwrap_or_else(|_| panic!("a list"));
        (files.into_iter().collect(), pages.into_iter().collect(), offline)
    }

    #[test]
    fn the_worker_keeps_the_files_that_any_page_may_need() {
        let files = ["a.1.css", "inter.3.woff2", "likes.4.js", "rt.5.js"].map(|name| format!("/shop/_a/{name}"));
        assert_eq!(listed(Precache::Assets, None), (files.to_vec(), Vec::new(), String::new()));
    }

    #[test]
    fn it_keeps_the_pages_that_are_the_same_for_everybody() {
        let (_, pages, offline) = listed(Precache::Pages, None);
        assert_eq!((pages, offline.as_str()), (vec!["/shop/".to_owned(), "/shop/offline".to_owned()], ""));
    }

    #[test]
    fn the_page_without_a_network_goes_with_all_that_it_shows() {
        let (files, pages, offline) = listed(Precache::Nothing, Some("/offline"));
        assert_eq!(files, ["/shop/_a/a.1.css", "/shop/_a/inter.3.woff2", "/shop/_a/logo-640.2.webp"]);
        assert_eq!((pages, offline.as_str()), (vec!["/shop/offline".to_owned()], "/shop/offline"));
    }

    #[test]
    fn a_page_of_one_person_is_no_page_for_everybody() {
        let error = Listed::of(&pages(), &worker(Precache::Assets, Some("/mine")), &outputs());
        let Err(Failure::Other(message)) = error else { panic!("an error") };
        assert_eq!(message, "no browser may keep the page `/mine` of `serviceWorker`: its answer is of one person");
    }

    #[test]
    fn the_version_changes_with_the_pages() {
        let version = |pages: &Pages| {
            let listed = Listed::of(pages, &worker(Precache::Pages, None), &outputs());
            listed.unwrap_or_else(|_| panic!("a list")).version
        };
        let mut others = pages();
        others.insert("/".to_owned(), page("another home", &[]));
        assert_eq!(version(&pages()), version(&pages()));
        assert_ne!(version(&pages()), version(&others));
    }

    #[test]
    fn the_answer_has_the_lists_before_the_code() {
        let mut all = Pages::new();
        assert!(add(&mut all, &worker(Precache::Nothing, None), &outputs()).is_ok());
        let (info, text) = &all["/sw.js"];
        assert_eq!(info.headers, [("content-type".to_owned(), TYPE.to_owned())]);
        let (list, code) = text.split_once('\n').expect("two lines");
        assert!(list.starts_with("const rtSite = { version: \""), "{list}");
        assert!(list.ends_with("\", files: [], pages: [], offline: \"\" };"), "{list}");
        assert_eq!(code, "work();");
        assert!(gone(&worker(Precache::Pages, None))["/sw.js"].1.contains("files: [], pages: []"));
    }
}
