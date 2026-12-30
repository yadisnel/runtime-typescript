//! What the router writes around the pages of a folder for the errors with a page of their own and for what waits (067
//! FR-006, FR-007).

use rtc_resolve::entries::entries;
use rtc_resolve::graph::build;
use rtc_resolve::provider::MemoryProvider;
use rtc_resolve::router::{Router, router};
use rtc_resolve::rules::Context;

const PAGE: &str = "export default () => 1;\n";

fn routed(files: &[(&str, &str)]) -> Router {
    let mut provider = MemoryProvider::default();
    for (path, text) in files {
        provider.insert_file(&format!("/p/{path}"), text.as_bytes().to_vec());
    }
    let context = Context { project: "/p".to_owned(), toolchain: "/t".to_owned(), ..Context::default() };
    let found = entries(&provider, "/p");
    let graph = build(&provider, &context, &found);
    assert_eq!(graph.diagnostics, []);
    router(&graph, &found.routes, &found.slots).expect("a router")
}

/// The lines of the router that have `part`.
fn lines(router: &Router, part: &str) -> Vec<String> {
    router.text.lines().filter(|line| line.contains(part)).map(|line| line.trim().to_owned()).collect()
}

#[test]
fn the_page_of_a_status_goes_before_the_error_page() {
    let found = routed(&[
        ("src/routes/_not-found.tsx", PAGE),
        ("src/routes/_error.tsx", PAGE),
        ("src/routes/shop/_error.tsx", PAGE),
        ("src/routes/shop/index.tsx", PAGE),
    ]);
    assert_eq!(
        lines(&found, "PAGE$0, []"),
        ["return drawn(ctx, (answer) => <Failing component={COVER$0} answer={answer}><Failing component={COVER$1} \
         answer={answer} status={404}><Failing component={COVER$2} answer={answer} except={[404]}>\
         <Loaded from={() => seen(ctx, PAGE$0, [], values)}>{(ctx) => <Shown component={PAGE$0} props={{ ctx }} />}\
         </Loaded></Failing></Failing></Failing>, []);",]
    );
}

#[test]
fn a_page_that_waits_is_inside_a_suspense() {
    let loader = "export const loader = () => 1;\nexport default () => 1;\n";
    let found = routed(&[("src/routes/_loading.tsx", PAGE), ("src/routes/index.tsx", loader)]);
    assert_eq!(
        lines(&found, "begun("),
        ["return begun(ctx, () => loaded(ctx, LOADER$0, [], values), (from, answer) => <Suspense \
         fallback={<Shown component={COVER$0} props={{ ctx }} />}><Arriving from={from}>{(data) => \
         <Shown component={PAGE$0} props={{ ctx: seen(ctx, PAGE$0, [], values), data }} \
         />}</Arriving></Suspense>, []);",]
    );
    assert_eq!(lines(&found, "Suspense }"), ["import { Arriving, begun, Suspense } from \"rt:ui/page\";"]);
}

#[test]
fn a_template_is_inside_the_layout_and_the_global_page_around_both() {
    let found = routed(&[
        ("src/routes/_template.tsx", PAGE),
        ("src/routes/_layout.tsx", PAGE),
        ("src/routes/_global-error.tsx", PAGE),
        ("src/routes/index.tsx", PAGE),
    ]);
    assert_eq!(
        lines(&found, "drawn(ctx"),
        ["return drawn(ctx, (answer) => <Failing component={COVER$0} answer={answer}><Shown \
         component={COVER$1} props={{ ctx, children: <Shown component={COVER$2} props={{ ctx, \
         children: <Loaded from={() => seen(ctx, PAGE$0, [], values)}>{(ctx) => <Shown \
         component={PAGE$0} props={{ ctx }} />}</Loaded> }} /> }} /></Failing>, []);",]
    );
}

#[test]
fn the_handlers_and_the_paths_without_a_route_have_the_page_of_their_folder() {
    let found = routed(&[
        ("src/routes/_layout.tsx", "export const generateMetadata = () => 1;\nexport default () => 1;\n"),
        ("src/routes/_not-found.tsx", PAGE),
        ("src/routes/admin/_forbidden.tsx", PAGE),
        ("src/routes/admin/users.ts", "export function GET() {}\n"),
        ("src/routes/api.ts", "export function GET() {}\n"),
    ]);
    let expected = ["places: [1, 0, 0, 1],", "routes: [0, 1],", "statuses: [[403, 404], [404]],"];
    for part in expected {
        assert!(found.text.contains(part), "{part}: {}", found.text);
    }
    assert_eq!(
        lines(&found, "drawn(ctx"),
        [
            "return drawn(ctx, (answer) => <Shown component={COVER$0} props={{ ctx, children: <Failing \
         component={COVER$1} answer={answer} status={404}><Failing component={COVER$2} answer={answer} \
         status={403}><Thrown error={error} /></Failing></Failing> }} />, \
         [(parent) => generatedWithout(ctx, COVER_GENERATE$0, parent), ]);",
            "return drawn(ctx, (answer) => <Shown component={COVER$0} props={{ ctx, children: <Failing \
         component={COVER$1} answer={answer} status={404}><Thrown error={error} /></Failing> }} />, \
         [(parent) => generatedWithout(ctx, COVER_GENERATE$0, parent), ]);",
        ]
    );
    assert_eq!(
        lines(&found, "guarded(ctx"),
        [
            "return guarded(ctx, REFUSALS, 0, () => called(ctx, GET$0, [], values));",
            "return guarded(ctx, REFUSALS, 1, () => called(ctx, GET$1, [], values));",
        ]
    );
}

#[test]
fn a_project_without_those_pages_has_no_code_for_them() {
    let found = routed(&[("src/routes/_layout.tsx", PAGE), ("src/routes/index.tsx", PAGE)]);
    for part in ["REFUSALS", "guarded", "Thrown", "Suspense"] {
        assert_eq!(lines(&found, part), [""; 0], "{part}");
    }
}

#[test]
fn the_files_that_are_wrong_are_said() {
    let nothing = "export const other = 1;\n";
    let found = routed(&[
        ("src/routes/_loading.tsx", nothing),
        ("src/routes/shop/_global-error.tsx", PAGE),
        ("src/routes/(group)/_global-error.tsx", PAGE),
        ("src/routes/index.tsx", PAGE),
    ]);
    let found: Vec<_> = found.diagnostics.iter().map(|one| (one.module.as_str(), one.message.as_str())).collect();
    let expected = [
        ("src/routes/_loading.tsx", "`_loading.tsx` exports no component by default"),
        (
            "src/routes/shop/_global-error.tsx",
            "`_global-error.tsx` goes directly in `src/routes/`, in a group or in the folder of a host",
        ),
    ];
    assert_eq!(found, expected);
}
