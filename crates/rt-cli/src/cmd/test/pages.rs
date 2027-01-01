//! What the tests of a file leave of the pages that they open in a browser: the screenshots that they
//! expect, compared with the ones that are kept, and the traces of the tests that fail.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use rt_encoding_core::from_base64;
use rt_json_core::Value;
use rt_std_browser::screenshots::{Change, Other, compared};
use rt_std_browser::trace::{self, file_name};

use super::records::Problem;
use super::snapshots::Changes;

/// The folder of the traces, in that of the project.
const TRACES: &str = ".rt/test-traces";

/// A screenshot that a test expects.
#[derive(Clone, Debug, PartialEq)]
pub struct Screenshot {
    /// Its name in the test.
    pub name: String,
    /// The browser that it is of, which draws the texts in its own way.
    pub engine: String,
    /// The part of the pixels that may be different.
    pub ratio: f64,
    /// The PNG, in base 64.
    pub image: String,
}

/// What a test leaves.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pages {
    /// The screenshots that it expects.
    pub screenshots: Vec<Screenshot>,
    /// The trace of each page, when it failed.
    pub traces: Vec<Value>,
}

/// Where the pages of a file of tests are kept.
#[derive(Clone, Copy, Debug)]
pub struct Place<'a> {
    /// The folder of the project.
    pub project: &'a Path,
    /// The file of the tests, from that folder.
    pub tests: &'a str,
}

impl Place<'_> {
    fn image(self, test: &str, screenshot: &Screenshot) -> PathBuf {
        let tests = self.project.join(self.tests);
        let folder = tests.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let name = format!("{}-{}-{}.png", file_name(test), file_name(&screenshot.name), screenshot.engine);
        tests.with_file_name("__snapshots__").join(folder).join(name)
    }

    fn traces(self, test: &str) -> PathBuf {
        Path::new(TRACES).join(self.tests).join(file_name(test))
    }
}

/// Compares the screenshots of the tests and writes the traces. It gives what changes in the images, and what each test
/// has to say of its own.
#[must_use]
pub fn settled(place: Place<'_>, pages: &BTreeMap<String, Pages>, update: bool) -> (Changes, Vec<(String, Problem)>) {
    let mut changes = Changes::default();
    let mut problems = Vec::new();
    let mut say = |test: &str, text: String| problems.push((test.to_owned(), Problem { text, ..Problem::default() }));
    let mut owners: BTreeMap<PathBuf, (&str, &str)> = BTreeMap::new();
    for (test, pages) in pages {
        for screenshot in &pages.screenshots {
            let path = place.image(test, screenshot);
            let own = (test.as_str(), screenshot.name.as_str());
            let (owner, name) = *owners.entry(path.clone()).or_insert(own);
            if (owner, name) != own {
                let text = format!(
                    "the screenshot {:?} has the same file as {name:?} of the test {owner:?}: give another name to one",
                    screenshot.name
                );
                say(test, text);
                continue;
            }
            let Some(taken) = from_base64(&screenshot.image) else {
                say(test, format!("the screenshot {:?} came broken", screenshot.name));
                continue;
            };
            match compared(&path, &taken, screenshot.ratio, update) {
                Ok(Change::None) => {}
                Ok(Change::Added) => changes.added += 1,
                Ok(Change::Updated) => changes.updated += 1,
                Err(other) => say(test, different(place, test, screenshot, (&taken, &other))),
            }
        }
        for (number, trace) in (1..).zip(&pages.traces) {
            say(test, traced(place, test, number, trace));
        }
    }
    (changes, problems)
}

/// Writes a trace of a test, and says where it is.
fn traced(place: Place<'_>, test: &str, number: u32, trace: &Value) -> String {
    let folder = place.traces(test).join(number.to_string());
    match trace::write(&place.project.join(&folder), test, trace, from_base64) {
        Ok(paths) => paths
            .iter()
            .map(|path| path.strip_prefix(place.project).unwrap_or(path).display().to_string())
            .fold("its page is in:".to_owned(), |text, path| text + "\n  " + &path),
        Err(error) => format!("cannot write the trace in `{}`: {error}", folder.display()),
    }
}

/// What a test that expects another screenshot says; the one of now goes beside the traces, with what is different.
fn different(place: Place<'_>, test: &str, screenshot: &Screenshot, (taken, other): (&[u8], &Other)) -> String {
    let mut message =
        format!("the screenshot {:?} is another one (`rt test -u` writes it): {}", screenshot.name, other.text);
    let folder = place.traces(test);
    let base = format!("{}-{}", file_name(&screenshot.name), screenshot.engine);
    let files = [("received", Some(taken)), ("difference", other.difference.as_deref())];
    for (what, bytes) in files.into_iter().filter_map(|(what, bytes)| Some((what, bytes?))) {
        let path = folder.join(format!("{base}-{what}.png"));
        let whole = place.project.join(&path);
        let written = fs::create_dir_all(place.project.join(&folder)).and_then(|()| fs::write(whole, bytes));
        let kept = match written {
            Ok(()) => format!("\n  {}", path.display()),
            Err(error) => format!("\n  cannot write `{}`: {error}", path.display()),
        };
        message.push_str(&kept);
    }
    message
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::path::PathBuf;
    use std::{env, fs, process};

    use rt_encoding_core::base64;
    use rt_json_core::parse;

    use super::{Pages, Place, Screenshot, settled};

    fn folder(name: &str) -> PathBuf {
        env::temp_dir().join(format!("rt-pages-{}-{name}", process::id()))
    }

    #[test]
    fn a_screenshot_is_kept_beside_its_tests_and_a_broken_one_is_told() {
        let project = folder("images");
        let place = Place { project: &project, tests: "tests/home.test.ts" };
        let of = |bytes: &[u8]| {
            let (name, engine) = ("the page".to_owned(), "chromium".to_owned());
            let screenshots = vec![Screenshot { name, engine, ratio: 0.0, image: base64(bytes) }];
            BTreeMap::from([("home > opens".to_owned(), Pages { screenshots, traces: Vec::new() })])
        };
        let (changes, problems) = settled(place, &of(b"one"), false);
        assert_eq!((changes.added, problems), (1, Vec::new()));
        let image = project.join("tests/__snapshots__/home.test.ts/home-opens-the-page-chromium.png");
        assert_eq!(fs::read(&image).expect("the image"), b"one");
        let (_, problems) = settled(place, &of(b"two"), false);
        let (test, problem) = &problems[0];
        assert_eq!(test, "home > opens");
        assert!(problem.text.contains("(`rt test -u` writes it)"), "{}", problem.text);
        let received = ".rt/test-traces/tests/home.test.ts/home-opens/the-page-chromium-received.png";
        assert!(problem.text.ends_with(received), "{}", problem.text);
        assert_eq!(fs::read(project.join(received)).expect("the new image"), b"two");
        fs::remove_dir_all(project).expect("removed");
    }

    #[test]
    fn two_screenshots_with_one_file_are_told() {
        let project = folder("same");
        let place = Place { project: &project, tests: "a.test.ts" };
        let of = |name: &str, bytes: &[u8]| {
            let (name, engine) = (name.to_owned(), "chromium".to_owned());
            Pages {
                screenshots: vec![Screenshot { name, engine, ratio: 0.0, image: base64(bytes) }],
                traces: Vec::new(),
            }
        };
        let pages =
            BTreeMap::from([("home".to_owned(), of("page top", b"one")), ("home page".to_owned(), of("top", b"two"))]);
        for update in [false, true] {
            let (_, problems) = settled(place, &pages, update);
            let text = "the screenshot \"top\" has the same file as \"page top\" of the test \"home\": give another name \
                        to one";
            assert_eq!((problems.len(), problems[0].0.as_str(), problems[0].1.text.as_str()), (1, "home page", text));
        }
        fs::remove_dir_all(project).expect("removed");
    }

    #[test]
    fn the_trace_of_a_page_says_where_it_is() {
        let project = folder("traces");
        let place = Place { project: &project, tests: "a.test.ts" };
        let trace = parse(b"{\"engine\":\"firefox\"}").expect("a trace");
        let pages = BTreeMap::from([("fails".to_owned(), Pages { screenshots: Vec::new(), traces: vec![trace] })]);
        let (_, problems) = settled(place, &pages, false);
        let own = ".rt/test-traces/a.test.ts/fails/1";
        let text = format!("its page is in:\n  {own}/trace.html\n  {own}/trace.json\n  {own}/console.txt");
        assert_eq!(problems[0].1.text, text);
        assert!(project.join(own).join("trace.html").is_file());
        fs::remove_dir_all(project).expect("removed");
    }
}
