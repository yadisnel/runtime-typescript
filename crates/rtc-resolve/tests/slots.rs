//! The slots of the layouts: the pages of the folders `@name` (067 FR-008).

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

/// The answer of each route of `files`, with its pattern before it.
fn answers(files: &[(&str, &str)]) -> Vec<String> {
    let (provider, found) = read(files);
    assert_eq!(found.diagnostics, []);
    let context = Context { project: "/p".to_owned(), toolchain: "/t".to_owned(), ..Context::default() };
    let graph = build(&provider, &context, &found);
    let router = router(&graph, &found.routes, &found.slots).expect("a router");
    assert_eq!(router.diagnostics, []);
    let text = lettered(&router.text);
    let calls = text.lines().filter(|line| line.contains("COVER$") && line.contains("PAGE$"));
    let calls = calls.filter(|line| !line.starts_with("import")).map(str::trim);
    found.routes.iter().zip(calls).map(|(route, call)| format!("{} {call}", route.pattern)).collect()
}

/// The problems of `files`, with the file of each one.
fn problems(files: &[(&str, &str)]) -> Vec<String> {
    let found = read(files).1.diagnostics;
    assert!(found.iter().all(|one| one.code == "route::slot"), "{found:?}");
    found.into_iter().map(|one| format!("{}: {}", one.file, one.message)).collect()
}

#[test]
fn a_layout_gets_the_page_of_each_slot_with_the_address() {
    let found = answers(&[
        ("dash/_layout.tsx", PAGE),
        ("dash/index.tsx", PAGE),
        ("dash/[id].tsx", PAGE),
        ("dash/@team/[member].tsx", LOADED),
        ("dash/@team/_default.tsx", PAGE),
        ("dash/@notes/index.tsx", PAGE),
    ]);
    assert_eq!(
        found,
        [
            "/dash return drawn(ctx, (answer) => among(answer, [[\"A\", 0]], 1, values, <Layered \
         answer={answer} at={0} slots={[{ name: \"notes\", page: \"B\", content: <Loaded from={() => \
         seen(ctx, PAGE$2, [], values)}>{(ctx) => <Shown component={PAGE$2} props={{ ctx }} />}</Loaded> }, \
         { name: \"team\", page: \"C\", content: <Loaded from={() => seen(ctx, PAGE$4, [], values)}>{(ctx) \
         => <Shown component={PAGE$4} props={{ ctx }} />}</Loaded> }]} layout={(children, slots) => <Shown \
         component={COVER$0} props={{ ctx, notes: slots[0], team: slots[1], children }} />}><Loaded from={() \
         => seen(ctx, PAGE$0, [], values)}>{(ctx) => <Shown component={PAGE$0} props={{ ctx }} \
         />}</Loaded></Layered>), []);",
            "/dash/:id return drawn(ctx, (answer) => among(answer, [[\"A\", 0]], 1, values, <Layered \
         answer={answer} at={0} slots={[{ name: \"notes\", page: \"\", content: null }, { name: \"team\", \
         page: \"D\", content: <Slotted from={() => loaded(ctx, LOADER$3, [\"member\"], values)}>{(data) => \
         <Shown component={PAGE$3} props={{ ctx: seen(ctx, PAGE$3, [\"member\"], values), data }} \
         />}</Slotted> }]} layout={(children, slots) => <Shown component={COVER$0} props={{ ctx, notes: \
         slots[0], team: slots[1], children }} />}><Loaded from={() => seen(ctx, PAGE$1, [\"id\"], \
         values)}>{(ctx) => <Shown component={PAGE$1} props={{ ctx }} />}</Loaded></Layered>), []);",
        ]
    );
}

#[test]
fn a_slot_has_its_own_layouts_and_error_pages() {
    let found = answers(&[
        ("_layout.tsx", PAGE),
        ("_not-found.tsx", PAGE),
        ("index.tsx", PAGE),
        ("@side/_layout.tsx", PAGE),
        ("@side/_error.tsx", PAGE),
        ("@side/_loading.tsx", PAGE),
        ("@side/index.tsx", LOADED),
        ("@side/@inner/index.tsx", PAGE),
    ]);
    assert_eq!(
        found,
        ["/ return drawn(ctx, (answer) => among(answer, [[\"A\", 0]], 1, values, <Layered answer={answer} \
         at={0} slots={[{ name: \"side\", page: \"B\", content: <Shown component={COVER$2} props={{ ctx, \
         inner: <Loaded from={() => seen(ctx, PAGE$2, [], values)}>{(ctx) => <Shown component={PAGE$2} \
         props={{ ctx }} />}</Loaded>, children: <Failing component={COVER$3} answer={answer}><Loading \
         answer={answer} fallback={<Shown component={COVER$4} props={{ ctx }} />}><Slotted from={() => \
         loaded(ctx, LOADER$1, [], values)}>{(data) => <Shown component={PAGE$1} props={{ ctx: seen(ctx, \
         PAGE$1, [], values), data }} />}</Slotted></Loading></Failing> }} /> }]} layout={(children, slots) \
         => <Shown component={COVER$0} props={{ ctx, side: slots[0], children }} />}><Failing \
         component={COVER$1} answer={answer} within={1} status={404}><Loaded from={() => seen(ctx, PAGE$0, \
         [], values)}>{(ctx) => <Shown component={PAGE$0} props={{ ctx }} />}</Loaded></Failing></Layered>), \
         []);"]
    );
}

#[test]
fn an_address_of_a_slot_alone_has_the_default_page_of_the_layout() {
    let found = answers(&[
        ("_layout.tsx", PAGE),
        ("_default.tsx", PAGE),
        ("index.tsx", PAGE),
        ("@side/(group)/news.tsx", PAGE),
    ]);
    assert_eq!(
        found,
        [
            "/ return drawn(ctx, (answer) => among(answer, [[\"A\", 0]], 1, values, <Layered answer={answer} \
         at={0} slots={[{ name: \"side\", page: \"\", content: null }]} layout={(children, slots) => <Shown \
         component={COVER$0} props={{ ctx, side: slots[0], children }} />}><Loaded from={() => seen(ctx, \
         PAGE$0, [], values)}>{(ctx) => <Shown component={PAGE$0} props={{ ctx }} />}</Loaded></Layered>), \
         []);",
            "/news return drawn(ctx, (answer) => among(answer, [[\"A\", 0]], 1, values, <Layered \
         answer={answer} at={0} slots={[{ name: \"side\", page: \"B\", content: <Loaded from={() => \
         seen(ctx, PAGE$2, [], values)}>{(ctx) => <Shown component={PAGE$2} props={{ ctx }} />}</Loaded> }]} \
         layout={(children, slots) => <Shown component={COVER$0} props={{ ctx, side: slots[0], children }} \
         />}><Loaded from={() => seen(ctx, PAGE$1, [], values)}>{(ctx) => <Shown component={PAGE$1} props={{ \
         ctx }} />}</Loaded></Layered>), []);",
        ]
    );
}

#[test]
fn the_page_of_an_error_has_the_default_page_of_the_slots() {
    let (provider, found) = read(&[
        ("_layout.tsx", PAGE),
        ("_not-found.tsx", PAGE),
        ("index.tsx", PAGE),
        ("@side/index.tsx", PAGE),
        ("@side/_default.tsx", PAGE),
    ]);
    let context = Context { project: "/p".to_owned(), toolchain: "/t".to_owned(), ..Context::default() };
    let graph = build(&provider, &context, &found);
    let text = router(&graph, &found.routes, &found.slots).expect("a router").text;
    assert!(text.contains("  const values: readonly string[] = [];\n  switch (covers) {"), "{text}");
    let text = lettered(&text);
    let line = text.lines().find(|line| line.contains("<Thrown")).expect("the page of an error");
    assert_eq!(
        line.trim(),
        "return drawn(ctx, (answer) => among(answer, [[\"A\", 0]], 1, null, <Layered answer={answer} at={0} \
         slots={[{ name: \"side\", page: \"B\", content: <Loaded from={() => seen(ctx, PAGE$2, [], \
         values)}>{(ctx) => <Shown component={PAGE$2} props={{ ctx }} />}</Loaded> }]} layout={(children, \
         slots) => <Shown component={COVER$0} props={{ ctx, side: slots[0], children }} />}><Failing \
         component={COVER$1} answer={answer} within={1} status={404}><Thrown error={error} \
         /></Failing></Layered>), []);"
    );
}

#[test]
fn a_slot_that_no_layout_can_get_is_an_error() {
    let layout = ("_layout.tsx", PAGE);
    let index = ("index.tsx", PAGE);
    assert_eq!(
        problems(&[index, ("@side/index.tsx", PAGE)]),
        ["src/routes/@side/index.tsx: no layout gets the slot `@side`: there is no `src/routes/_layout.tsx`",]
    );
    assert_eq!(
        problems(&[layout, index, ("@my-side/index.tsx", PAGE)]),
        ["src/routes/@my-side/index.tsx: `my-side` cannot be the name of a prop of the layout",]
    );
    assert_eq!(
        problems(&[layout, index, ("@children/index.tsx", PAGE)]),
        ["src/routes/@children/index.tsx: `children` cannot be the name of a prop of the layout",]
    );
    assert_eq!(
        problems(&[layout, index, ("@side/news.tsx", PAGE)]),
        ["src/routes/@side/news.tsx: no page has the address `/news`: write it, or `src/routes/_default.tsx`",]
    );
    assert_eq!(
        problems(&[layout, index, ("@side/index.tsx", PAGE), ("@side/(a)/index.tsx", PAGE)]),
        ["src/routes/@side/index.tsx: src/routes/@side/(a)/index.tsx and src/routes/@side/index.tsx both \
         serve /; rename one of them",]
    );
    assert_eq!(
        problems(&[layout, index, ("@side/index.tsx", PAGE), ("@side/news.ts", "export const GET = 1;\n")]),
        ["src/routes/@side/news.ts: a slot has only pages, which are `.tsx` files",]
    );
}
