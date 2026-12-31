//! The intercepting routes: the pages of the folders `(.)name`, `(..)name` and `(...)name`.

mod marked;

use marked::lettered;
use rtc_resolve::entries::{Entries, entries};
use rtc_resolve::graph::build;
use rtc_resolve::provider::MemoryProvider;
use rtc_resolve::router::router;
use rtc_resolve::rules::Context;

const PAGE: &str = "export default () => 1;\n";
const LOADED: &str = "export const loader = () => 1;\nexport default () => 1;\n";

fn read(files: &[(&str, &str)]) -> (MemoryProvider, Entries) {
    let mut provider = MemoryProvider::default();
    for (path, text) in files {
        provider.insert_file(&format!("/p/src/routes/{path}"), text.as_bytes().to_vec());
    }
    let found = entries(&provider, "/p");
    (provider, found)
}

/// What the router answers with for `pattern`.
fn answer(files: &[(&str, &str)], pattern: &str) -> String {
    let (provider, found) = read(files);
    assert_eq!(found.diagnostics, []);
    let context = Context { project: "/p".to_owned(), toolchain: "/t".to_owned(), ..Context::default() };
    let graph = build(&provider, &context, &found);
    let router = router(&graph, &found).expect("a router");
    assert_eq!(router.diagnostics, []);
    let at = found.routes.iter().position(|route| route.pattern == pattern).expect("the route");
    let text = lettered(&router.text);
    let answers = text.split("  switch (route) {\n").nth(1).expect("the answers");
    let own = answers.lines().filter(|line| line.trim_start().starts_with("return "));
    own.map(str::trim).nth(at).expect("the answer").to_owned()
}

/// The problems of `files`, with the file of each one.
fn problems(files: &[(&str, &str)]) -> Vec<String> {
    let found = read(files).1.diagnostics;
    assert!(found.iter().all(|one| one.code == "route::intercept"), "{found:?}");
    found.into_iter().map(|one| format!("{}: {}", one.file, one.message)).collect()
}

/// The address that the page `file` intercepts, the folder of its layout and its slot.
fn place(file: &str) -> (String, String, Option<String>) {
    let mut files =
        vec![(file, PAGE), ("photo/[id].tsx", PAGE), ("feed/photo/[id].tsx", PAGE), ("a/photo/[id].tsx", PAGE)];
    files
        .extend(["_layout.tsx", "feed/_layout.tsx", "a/b/_layout.tsx", "a/b/(g)/_layout.tsx"].map(|path| (path, PAGE)));
    let found = read(&files).1;
    assert_eq!(found.diagnostics, []);
    let [one] = found.intercepts.as_slice() else { panic!("{:?}", found.intercepts) };
    assert_eq!(one.page.file, format!("src/routes/{file}"));
    assert!(found.routes.iter().all(|route| route.file != one.page.file));
    (one.page.pattern.clone(), one.parent.clone(), one.slot.clone())
}

#[test]
fn the_marks_are_relative_to_the_address_of_the_folder() {
    let own = |pattern: &str, parent: &str, slot: Option<&str>| {
        (pattern.to_owned(), format!("src/routes/{parent}"), slot.map(str::to_owned))
    };
    assert_eq!(place("feed/(.)photo/[id].tsx"), own("/feed/photo/:id", "feed/", None));
    assert_eq!(place("feed/(..)photo/[id].tsx"), own("/photo/:id", "feed/", None));
    assert_eq!(place("feed/@modal/(..)photo/[id].tsx"), own("/photo/:id", "feed/", Some("modal")));
    assert_eq!(place("feed/@modal/(.)photo/[id].tsx"), own("/feed/photo/:id", "feed/", Some("modal")));
    assert_eq!(place("a/b/(..)photo/[id].tsx"), own("/a/photo/:id", "a/b/", None));
    assert_eq!(place("a/b/(g)/(..)photo/[id].tsx"), own("/a/photo/:id", "a/b/(g)/", None));
    assert_eq!(place("a/b/(..)(..)photo/[id].tsx"), own("/photo/:id", "a/b/", None));
    assert_eq!(place("a/b/(...)photo/[id].tsx"), own("/photo/:id", "a/b/", None));
    assert_eq!(place("(.)photo/[id].tsx"), own("/photo/:id", "", None));
}

const FEED: [(&str, &str); 4] =
    [("_layout.tsx", PAGE), ("feed/_layout.tsx", PAGE), ("feed/index.tsx", PAGE), ("photo/[id].tsx", PAGE)];

#[test]
fn a_page_in_a_slot_goes_alone() {
    let files = [&FEED[..], &[("feed/@modal/(..)photo/[id].tsx", LOADED), ("feed/@side/index.tsx", PAGE)]].concat();
    let own = answer(&files, "/photo/:id");
    let (condition, rest) = own.split_once(" ? ").expect("a condition");
    assert_eq!(condition, "return over(ctx, [[\"A\", 0], [\"B\", 0]], values)");
    let (one, other) = rest.split_once(" : drawn(").expect("both answers");
    assert!(
        one.starts_with("drawn(ctx, (answer) => beside(answer, [[\"A\", 0], [\"B\", 0]], \"modal\", values, "),
        "{one}"
    );
    assert!(one.contains("{ name: \"modal\", page: \"D\", content: <Slotted from={() => loaded(ctx, LOADER$"), "{one}");
    assert!(one.contains("{ name: \"side\", page: \"\", content: null }"), "{one}");
    assert!(one.contains("}><></></Layered></Layered>"), "nothing asks for the page below: {one}");
    assert!(!other.contains("LOADER$"), "{other}");
}

#[test]
fn a_page_without_a_slot_takes_the_place_of_the_content() {
    let files = [&FEED[..], &[("feed/(..)photo/[id].tsx", PAGE), ("feed/(..)photo/_error.tsx", PAGE)]].concat();
    let own = answer(&files, "/photo/:id");
    let start = "return over(ctx, [[\"A\", 0], [\"B\", 0]], values) ? drawn(ctx, (answer) => instead(answer, among(answer, \
                 [[\"A\", 0], [\"B\", 0]], 2, values, ";
    assert!(own.starts_with(start), "{own}");
    assert!(own.contains("<Failing component={COVER$"), "{own}");
    assert_eq!(own.matches("among(").count(), 2, "{own}");
}

#[test]
fn a_page_of_the_build_is_intercepted_too() {
    let paths =
        "export const prerender = true;\nexport async function paths() { return []; }\nexport default () => 1;\n";
    let files = [&FEED[..3], &[("photo/[id].tsx", paths), ("feed/@modal/(..)photo/[id].tsx", PAGE)]].concat();
    let own = answer(&files, "/photo/:id");
    let (condition, rest) = own.split_once(" ? ").expect("a condition");
    assert_eq!(condition, "return over(ctx, [[\"A\", 0], [\"B\", 0]], values)");
    let (one, other) = rest.split_once(" : still(ctx, STILL_SITE, \"/photo/:id\", values, ").expect("both answers");
    assert!(one.contains("beside(answer, "), "{one}");
    assert!(!other.contains("over("), "{other}");
}

#[test]
fn the_middleware_of_the_address_and_of_the_folder_are_around_the_page() {
    let middleware = [("middleware.ts", PAGE), ("photo/middleware.ts", PAGE), ("feed/middleware.ts", PAGE)];
    let files = [&FEED[..], &middleware, &[("feed/(..)photo/[id].tsx", PAGE)]].concat();
    let own = answer(&files, "/photo/:id");
    let start = "return through(ctx, M$0, (ctx) => through(ctx, M$2, (ctx) => over(ctx, ";
    assert!(own.starts_with(start), "{own}");
    assert!(own.contains(", values) ? through(ctx, M$1, (ctx) => drawn(ctx, "), "{own}");
}

#[test]
fn the_innermost_layout_goes_first() {
    let files = [&FEED[..], &[("(.)photo/[id].tsx", PAGE), ("feed/(..)photo/[id].tsx", PAGE)]].concat();
    let own = answer(&files, "/photo/:id");
    let places: Vec<&str> =
        own.split("over(ctx, ").skip(1).map(|part| part.split(", values)").next().unwrap()).collect();
    assert_eq!(places, ["[[\"A\", 0], [\"B\", 0]]", "[[\"A\", 0]]"]);
}

#[test]
fn a_page_that_nothing_would_show_is_an_error() {
    let with = |more: &[(&'static str, &'static str)]| problems(&[&FEED[..], more].concat());
    let of = |file: &str, message: &str| vec![format!("src/routes/{file}: {message}")];
    let expected = "no page has the address `/user/:id`, which a full load shows";
    assert_eq!(with(&[("feed/(..)user/[id].tsx", PAGE)]), of("feed/(..)user/[id].tsx", expected));
    let expected = "`(..)(..)photo` goes above `src/routes`";
    assert_eq!(with(&[("feed/(..)(..)photo/[id].tsx", PAGE)]), of("feed/(..)(..)photo/[id].tsx", expected));
    let expected = "no layout shows the page: there is no `src/routes/other/_layout.tsx`";
    assert_eq!(with(&[("other/(..)photo/[id].tsx", PAGE)]), of("other/(..)photo/[id].tsx", expected));
    let expected = "an intercepting route has only pages, which are `.tsx` files";
    let handler = "export const GET = () => new Response();\n";
    assert_eq!(with(&[("feed/(..)photo/[id].ts", handler)]), of("feed/(..)photo/[id].ts", expected));
    let expected = "`(.)b` is inside `(.)a`, which intercepts already";
    assert_eq!(with(&[("feed/(.)a/(.)b/index.tsx", PAGE)]), of("feed/(.)a/(.)b/index.tsx", expected));
    let expected = "`/photo/:id` does not begin with the parameters of `/:team`, which the layout needs";
    let team = [("[team]/_layout.tsx", PAGE), ("[team]/(..)photo/[id].tsx", PAGE)];
    assert_eq!(with(&team), of("[team]/(..)photo/[id].tsx", expected));
    let expected = "`src/routes/feed/(..)photo/[id].tsx` intercepts `/photo/:id` in the same layout";
    let two = [("feed/(..)photo/[id].tsx", PAGE), ("feed/@modal/(..)photo/[id].tsx", PAGE)];
    assert_eq!(with(&two), of("feed/@modal/(..)photo/[id].tsx", expected));
}

#[test]
fn a_layout_with_parameters_shows_the_pages_below_it() {
    let files = [
        ("[team]/_layout.tsx", PAGE),
        ("[team]/index.tsx", PAGE),
        ("[team]/task/[id].tsx", PAGE),
        ("[team]/@modal/(.)task/[id].tsx", PAGE),
    ];
    assert!(answer(&files, "/:team/task/:id").starts_with("return over(ctx, [[\"A\", 1]], values) ? "));
}
