//! What a build of `rt dev` says of its islands, for the pages that are open.

use rt_project::analysis::{Analysis, analyse_with};
use rt_project::assets::Making;
use rt_project::hot::{Islands, Place};
use rt_project::pool::{Threads, deep};
use rt_project::{manifest, project};
use rtc_resolve::provider::MemoryProvider;
use rtc_types::Library;

use crate::{MANIFEST, Nothing, add_files, built, found, root};

const MAIN: &str = "import { Page } from \"./page.tsx\";\nexport default { fetch: () => new Response(Page.name) };\n";
const PAGE: &str = "import type { JSX } from \"rt:ui\";\nimport { Counter } from \"./counter.tsx\";\n\
    import { title } from \"./both.ts\";\n\
    export function Page(): JSX.Element {\n  return <main><h1>{title}</h1><Counter start={1} /></main>;\n}\n";
const COUNTER: &str = "import { island, type JSX, signal } from \"rt:ui\";\nimport { step } from \"./step.ts\";\n\
    import { title } from \"./both.ts\";\n\
    function Button({ start }: { start: number }): JSX.Element {\n  const [count, setCount] = signal(start);\n  \
    return <button title={title} onClick={() => setCount(count() + step)}>{count()}</button>;\n}\n\
    export const Counter = island(Button, { load: \"load\" });\n";
const FILES: [(&str, &str); 5] = [
    ("main.ts", MAIN),
    ("page.tsx", PAGE),
    ("counter.tsx", COUNTER),
    ("step.ts", "export const step = 1;\n"),
    ("both.ts", "export const title = \"both\";\n"),
];

/// The files of the project with `changed` in the place of its own.
fn provider(changed: &[(&str, &str)]) -> MemoryProvider {
    let mut provider = MemoryProvider::default();
    for (path, text) in FILES.iter().chain(changed) {
        provider.insert_file(&format!("/p/src/{path}"), text.as_bytes().to_vec());
    }
    provider
}

/// What `rt dev` builds.
fn hot(changed: &[(&str, &str)]) -> Analysis {
    let mut provider = provider(changed);
    add_files(&mut provider, &root().join("std"), &project::toolchain().join("std"));
    let manifest = manifest::read(MANIFEST, 0).expect("a right manifest");
    let project = project::Project { folder: "/p".into(), manifest };
    let making = (Threads(2), Making::Whole { kept: &Nothing, library: &Library::default() });
    let analysis = deep(|| analyse_with(&project, &[], making, &provider).expect("a project"));
    assert_eq!(found(&analysis), []);
    analysis
}

fn only(islands: &Islands) -> &Place {
    let (Some(place), 1) = (islands.places.values().next(), islands.places.len()) else { panic!("{islands:?}") };
    place
}

/// The files of the islands of `analysis`, inside `src`.
fn files(analysis: &Analysis) -> Vec<String> {
    let all = analysis.assets.islands.files.iter();
    all.map(|path| path.strip_prefix("/p/src").expect("a file of the project").display().to_string()).collect()
}

#[test]
fn the_files_of_the_islands_are_those_that_the_server_has_in_nothing_else() {
    let analysis = hot(&[]);
    assert_eq!(files(&analysis), ["counter.tsx", "step.ts"]);
    let islands = &analysis.assets.islands;
    let addresses: Vec<String> = analysis.assets.outputs.iter().map(|output| format!("/_a/{}", output.name)).collect();
    let (module, _) = only(islands).address.split_once('#').expect("a module and a name");
    assert!(addresses.iter().any(|address| address == module), "{module} {addresses:?}");
    assert!(addresses.contains(&islands.runtime), "{} {addresses:?}", islands.runtime);
    // What else a module exports may be of the server too.
    let more = format!("{COUNTER}export const size = 2;\n");
    assert_eq!(files(&hot(&[("counter.tsx", &more)])), [""; 0]);
    let with_type = format!("{COUNTER}export type Size = number;\n");
    assert_eq!(files(&hot(&[("counter.tsx", &with_type)])), ["counter.tsx", "step.ts"]);
    // The other builds have nothing to change.
    assert_eq!(built(provider(&[]), false).assets.islands, Islands::default());
}

#[test]
fn an_island_is_at_another_place_when_its_code_changes() {
    let before = hot(&[]).assets.islands;
    let markup = COUNTER.replace("<button title={title}", "<button class=\"big\" title={title}");
    let after = hot(&[("counter.tsx", &markup)]).assets.islands;
    assert_ne!(only(&after).address, only(&before).address);
    assert_eq!((&after.runtime, &only(&after).given), (&before.runtime, &only(&before).given));
    let part = hot(&[("step.ts", "export const step = 2;\n")]).assets.islands;
    assert_ne!(only(&part).address, only(&before).address);
    // The runtime is the same when an island uses more of it.
    let more = COUNTER
        .replace("signal } from", "effect, signal } from")
        .replace("  return <", "  effect(() => {\n    count();\n  });\n  return <");
    assert_eq!(hot(&[("counter.tsx", &more)]).assets.islands.runtime, before.runtime);
}

#[test]
fn an_island_with_other_props_is_given_another_thing() {
    let before = hot(&[]).assets.islands;
    let props = COUNTER.replace("{ start: number }", "{ start: number; name?: string }");
    let after = hot(&[("counter.tsx", &props)]).assets.islands;
    assert_ne!(only(&after).given, only(&before).given);
}
