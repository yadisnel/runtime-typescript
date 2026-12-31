//! The modules that the browser gets for the islands of a project, with the standard library
//! of the repository.

mod hot;
mod loads;
mod messages;
mod order;
mod server;

use std::fs;
use std::path::{Path, PathBuf};

use rt_project::analysis::{Analysis, analyse_script, analyse_with};
use rt_project::assets::Making;
use rt_project::disk::Disk;
use rt_project::hosted::hosted;
use rt_project::pool::{Threads, deep};
use rt_project::{manifest, project};
use rtc_assets::image::Kept;
use rtc_diag::Code;
use rtc_resolve::provider::MemoryProvider;

/// What the runtime of the browser may weigh with brotli.
const RUNTIME_LIMIT: usize = 6 * 1024;
/// What the client router may add to it.
const ROUTER_LIMIT: usize = 4 * 1024;
const MANIFEST: &str = "[package]\nname = \"p\"\nversion = \"0.1.0\"\n";
const ISLAND: &str = "import { island, signal } from \"rt:ui\";\n";

/// No build came before.
struct Nothing;

impl Kept for Nothing {
    fn read(&self, _: &str) -> Option<Vec<u8>> {
        None
    }

    fn write(&self, _: &str, _: &[u8]) {}
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Adds the files of `folder` to `provider`, in the folder `at`.
fn add_files(provider: &mut MemoryProvider, folder: &Path, at: &Path) {
    for entry in fs::read_dir(folder).expect("a folder") {
        let entry = entry.expect("an entry");
        let (path, at) = (entry.path(), at.join(entry.file_name()));
        if path.is_dir() {
            add_files(provider, &path, &at);
        } else {
            provider.insert_file(&at.to_string_lossy(), fs::read(&path).expect("a file"));
        }
    }
}

/// The project whose files `provider` has in `/p`, built for the browser.
fn built(provider: MemoryProvider, is_release: bool) -> Analysis {
    built_with("", provider, is_release)
}

/// The same with `settings` in its manifest.
fn built_with(settings: &str, mut provider: MemoryProvider, is_release: bool) -> Analysis {
    add_files(&mut provider, &root().join("std"), &project::toolchain().join("std"));
    let manifest = manifest::read(&format!("{MANIFEST}{settings}"), 0).expect("a right manifest");
    let project = project::Project { folder: "/p".into(), manifest };
    let making = (Threads(2), Making::Files { kept: &Nothing, cdn: None, is_static: false, is_release });
    deep(|| analyse_with(&project, &[], making, &provider).expect("a project"))
}

/// The project of the system test of the islands.
fn example(is_release: bool) -> Analysis {
    let mut provider = MemoryProvider::default();
    add_files(&mut provider, &root().join("e2e/programs/islands"), Path::new("/p"));
    built(provider, is_release)
}

/// A project whose `src/page.tsx`, after the imports of an island, is `text`.
fn page(text: &str) -> Analysis {
    let mut provider = MemoryProvider::default();
    let main = b"import \"./page.tsx\";\nexport default { fetch: () => new Response(\"\") };\n".to_vec();
    provider.insert_file("/p/src/main.ts", main);
    provider.insert_file("/p/src/page.tsx", format!("{ISLAND}{text}").into_bytes());
    built(provider, true)
}

/// The bytes with brotli of the modules that are not of the islands.
fn runtime_size(analysis: &Analysis) -> usize {
    let modules = analysis.assets.outputs.iter().filter(|output| output.name.starts_with("rt."));
    modules.map(|output| output.brotli.as_ref().unwrap_or(&output.plain).len()).sum()
}

/// The text of the only module of the browser whose name starts with `name`.
fn module<'a>(analysis: &'a Analysis, name: &str) -> &'a str {
    let mut all = analysis.assets.outputs.iter().filter(|output| output.name.starts_with(name));
    let (Some(only), None) = (all.next(), all.next()) else { panic!("one module {name}") };
    std::str::from_utf8(&only.plain).expect("a text")
}

/// The project of `src/page.tsx`, which is `text`.
fn whole_page(text: &str, is_release: bool) -> Analysis {
    let mut provider = MemoryProvider::default();
    let main = b"import \"./page.tsx\";\nexport default { fetch: () => new Response(\"\") };\n".to_vec();
    provider.insert_file("/p/src/main.ts", main);
    provider.insert_file("/p/src/page.tsx", text.as_bytes().to_vec());
    built(provider, is_release)
}

/// The program of the tests has the server functions before what gives them the application, and the browser that a test
/// opens asks for them by the same names.
#[test]
fn an_island_asks_the_server_of_a_test_by_the_names_that_it_has() {
    const MAIN: &str = ".rt/test/main.ts";
    let mut provider = MemoryProvider::default();
    add_files(&mut provider, &root().join("std"), &project::toolchain().join("std"));
    let mut add = |path: &str, text: &str| provider.insert_file(&format!("/p/{path}"), text.as_bytes().to_vec());
    let server = "import { action } from \"rt:http\";\nexport const like = action((_, n: i32): i32 => n + 1);\n";
    add("src/like.server.ts", server);
    let island = "import { useAction } from \"rt:ui\";\nimport { like } from \"./like.server.ts\";\n\
                  function Button() {\n  const [send] = useAction(like);\n  return <button type=\"button\" \
                  onClick={() => send(1)}>Like</button>;\n}\nexport const Like = island(Button);\n";
    add("src/like.tsx", &format!("import {{ island }} from \"rt:ui\";\n{island}"));
    let page = "import { Like } from \"../like.tsx\";\nexport default function Home() {\n  return <Like />;\n}\n";
    add("src/routes/index.tsx", page);
    let project = project::Project { folder: "/p".into(), manifest: manifest::read(MANIFEST, 0).expect("a manifest") };
    let application = hosted(&project, "../../", Threads(2), &provider).expect("a project").expect("an application");
    provider.insert_file("/p/.rt/test/application.tsx", application.into_bytes());
    provider.insert_file(&format!("/p/{MAIN}"), b"import \"./application.tsx\";\n".to_vec());
    let making = (Threads(2), Making::Files { kept: &Nothing, cdn: None, is_release: false, is_static: false });
    let analysis = deep(|| analyse_script(&project, MAIN.to_owned(), making, &provider).expect("a project"));
    assert_eq!(found(&analysis), []);
    let program = &analysis.checked.program;
    let [like] = &program.functions.as_ref().expect("the functions of the tests").all[..] else {
        panic!("one function")
    };
    let island = module(&analysis, "like.");
    assert!(island.contains(&format!("/_rt/fn/{}\"", like.name)), "{island}");
    let place = |name: &str| program.modules.iter().position(|module| module.name == name).expect("the module");
    let order = ["src/like.server.ts", rtc_types::FUNCTIONS, ".rt/test/application.tsx"].map(place);
    assert!(order.is_sorted() && place(MAIN) > order[2], "{order:?}");
}

fn found(analysis: &Analysis) -> Vec<(&str, &str)> {
    analysis.found.iter().map(|one| (one.code, one.message.as_str())).collect()
}

#[test]
fn the_browser_gets_a_module_for_the_islands_and_the_runtime() {
    for (is_release, folder) in [(false, "islands-dev"), (true, "islands-release")] {
        let analysis = example(is_release);
        assert_eq!(found(&analysis), []);
        // The browser of a developer can load them from here.
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(folder);
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).expect("a folder");
        for output in &analysis.assets.outputs {
            fs::write(folder.join(&output.name), &output.plain).expect("a file");
            assert_eq!(output.media_type, "text/javascript; charset=utf-8", "{}", output.name);
        }
        let mut stems: Vec<&str> =
            analysis.assets.outputs.iter().filter_map(|output| output.name.split('.').next()).collect();
        stems.sort_unstable();
        assert!(stems.contains(&"likes"), "{stems:?}");
        let size = runtime_size(&analysis);
        assert!(!is_release || size < RUNTIME_LIMIT, "{stems:?} {size}");
    }
}

#[test]
fn the_full_example_has_a_module_for_its_chat_and_one_for_its_tasks() {
    let mut provider = MemoryProvider::default();
    for folder in ["src", "assets", "migrations"] {
        add_files(&mut provider, &root().join("examples/fullstack").join(folder), &Path::new("/p").join(folder));
    }
    let analysis = built(provider, true);
    assert_eq!(found(&analysis), []);
    // A browser can load them from here.
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("islands-fullstack");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).expect("a folder");
    for output in &analysis.assets.outputs {
        fs::write(folder.join(&output.name), &output.plain).expect("a file");
    }
    assert!(module(&analysis, "conversation.").contains("/_rt/fn/"));
    assert!(module(&analysis, "task-list.").contains("/_rt/fn/"));
}

#[test]
fn the_runtime_sends_what_the_manifest_asks_for() {
    let runtime = |settings: &str| {
        let mut provider = MemoryProvider::default();
        add_files(&mut provider, &root().join("e2e/programs/measured"), Path::new("/p"));
        let analysis = built_with(settings, provider, true);
        assert_eq!(found(&analysis), []);
        // A browser can load them from here.
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("islands-beacons");
        fs::create_dir_all(&folder).expect("a folder");
        for name in ["rt.", "cart."] {
            fs::write(folder.join(format!("{name}js")), module(&analysis, name)).expect("a file");
        }
        module(&analysis, "rt.").to_owned()
    };
    assert!(!runtime("").contains("sendBeacon"));
    let vitals = runtime("[observability]\nrum = true\n");
    assert!(vitals.contains("/_rt/vitals") && !vitals.contains("/_rt/client-errors"), "{vitals}");
    let both = runtime(concat!(
        "[routing]\nbase_path = \"/app\"\n",
        "[observability]\nrum = { sample = 1 }\nerrors = { endpoint = \"https://e.example\" }\n",
    ));
    assert!(["/app", "/_rt/vitals", "/_rt/client-errors"].iter().all(|part| both.contains(part)), "{both}");
}

#[test]
fn what_the_browser_cannot_have_is_an_error_at_its_island() {
    let props = page("export const A = island((props: { of: () => void }) => <p onClick={props.of}></p>);\n");
    let expected = "the prop `of` has the type `() => void`, which cannot travel to the browser";
    assert_eq!(found(&props), [(Code::UiIslandProps.name(), expected)]);
    let own = page("const A = island(() => <p>{signal(1)[0]()}</p>);\nexport const all = [A];\n");
    let expected = "the browser asks for an island by the name of its export, and this one has none";
    assert_eq!(found(&own), [(Code::UiNotInBrowser.name(), expected)]);
}

#[test]
fn a_project_without_islands_has_no_module() {
    let analysis = page("export const count = (): number => signal(island.length)[0]();\n");
    assert_eq!(found(&analysis), []);
    assert_eq!(analysis.assets.outputs, []);
}

#[test]
fn what_only_the_browser_runs_is_an_error_outside_an_island() {
    let imports = "import { effect as run, onMount, Portal, type JSX } from \"rt:ui\";\n";
    let code = |analysis: &Analysis| {
        let all = analysis
            .found
            .iter()
            .map(|one| (one.code, one.message.split(" works").next().unwrap_or_default().to_owned()));
        all.collect::<Vec<_>>()
    };
    let parts = "function useSize(): void { run(() => {}); }\n\
                 function Button(): JSX.Element { useSize(); return <button onClick={() => {}}>a</button>; }\n\
                 function Page(): JSX.Element { onMount(() => {}); return <Portal><p>b</p></Portal>; }\n";
    let none = page(&format!(
        "{imports}{parts}export const uses = [typeof island, typeof signal];\nexport const all = [Button, Page];\n"
    ));
    let wrong = |what: &str| (Code::UiClientOnly.name(), what.to_owned());
    let of_page = [wrong("`onMount`"), wrong("`Portal`")];
    let of_button = [wrong("`effect`"), wrong("The handler `onClick`")];
    assert_eq!(code(&none), [of_button.as_slice(), &of_page].concat());
    let island = "export const A = island(() => <p>{signal(1)[0]()}<Button /></p>);\n";
    let some = page(&format!("{imports}{parts}{island}export const all = [Page];\n"));
    assert_eq!(code(&some), of_page, "an island has the button and what it uses");
}

const ISLANDS: &str = "import { island, signal, Suspense, For, Show, type JSX } from \"rt:ui\";\n\
    export const A = island(() => { const [n, set] = signal(1); return <p onClick={() => set(2)}>{n()}</p>; });\n";

#[test]
fn a_page_with_a_link_has_what_follows_it() {
    let text =
        "import { Link, type JSX } from \"rt:ui\";\nexport const go = (): JSX.Element => <Link href=\"/a\">a</Link>;\n";
    let analysis = whole_page(text, true);
    assert_eq!(found(&analysis), []);
    let runtime = module(&analysis, "rt.");
    assert!(runtime.contains("popstate") && runtime.contains("data-rt-link"), "{runtime}");
    let routes = analysis.checked.program.modules.iter().find(|module| module.name.starts_with("rt:ui/routes"));
    let written = format!("{:?}", routes.expect("the routes").ast);
    assert!(written.contains("/rt."), "the page knows where the module is: {written}");
}

#[test]
fn the_router_is_small_and_only_for_the_programs_with_links_or_actions() {
    let without = whole_page(ISLANDS, true);
    assert_eq!(found(&without), []);
    assert!(!module(&without, "rt.").contains("popstate"));
    let action = whole_page(&format!("import {{ useAction }} from \"rt:ui\";\n{ISLANDS}"), true);
    assert!(module(&action, "rt.").contains("popstate"), "an action may change the page");
    let link = "import { useRouter } from \"rt:ui\";\n\
        export const B = island(() => <p onClick={() => { useRouter().back(); }}>b</p>);\n";
    let with = whole_page(&format!("{link}{ISLANDS}"), true);
    assert_eq!(found(&with), []);
    let (before, after) = (runtime_size(&without), runtime_size(&with));
    assert!(after - before < ROUTER_LIMIT, "{before} and {after} with the router");
}

#[test]
fn an_island_asks_for_the_address_by_its_type() {
    let text = "import { island, useParams, useSearchParams } from \"rt:ui\";\n\
        interface Query { page?: i64; tags: string[]; near: number; isOpen: boolean; sort: \"a\" | \"b\" }\n\
        export const A = island(() => {\n\
          const query = useSearchParams<Query>();\n\
          const path = useParams<{ slug: string }>();\n\
          return <p>{query().page}{query().tags.length}{path().slug}</p>;\n\
        });\n";
    let analysis = whole_page(text, false);
    assert_eq!(found(&analysis), []);
    let page = module(&analysis, "page.");
    for part in ["page: \"t\"", "tags: \"t*\"", "near: \"n\"", "isOpen: \"b\"", "sort: \"t\"", "slug: \"t\"", "null"] {
        assert!(page.contains(part), "{part} in {page}");
    }
}

/// What the browser runs is not compiled, so only the rules of the compiled code are not for it.
#[test]
fn the_code_of_the_browser_has_no_type_error() {
    let folder = root().join("std");
    let project = project::Project::find(&folder, None).expect("the library");
    let client = fs::read_dir(folder.join("ui/client")).expect("the folder");
    let files: Vec<PathBuf> = client.map(|entry| entry.expect("a file").path()).collect();
    let making = (Threads(2), Making::Types);
    let analysis = deep(|| analyse_with(&project, &files, making, &Disk).expect("the modules"));
    let of_types: Vec<_> = analysis.found.iter().filter(|one| !one.code.starts_with("strict::")).collect();
    assert!(of_types.is_empty(), "{of_types:#?}");
}

/// The text of the module of the server with the source maps, none for a program that does not have it.
fn maps(analysis: &Analysis) -> Option<String> {
    let mut modules = analysis.checked.program.modules.iter();
    modules.find(|module| module.name == "rt:trace/module_maps.ts").map(|module| format!("{:?}", module.ast))
}

/// They say how the program is written, so no file that the browser may ask for has them or names them.
#[test]
fn the_source_maps_stay_in_the_server() {
    let endpoint = "[observability.errors]\nendpoint = \"https://key@errors.example/1\"\n";
    for is_release in [false, true] {
        let mut provider = MemoryProvider::default();
        add_files(&mut provider, &root().join("e2e/programs/islands"), Path::new("/p"));
        let analysis = built_with(endpoint, provider, is_release);
        assert_eq!(found(&analysis), []);
        let kept = maps(&analysis).expect("the maps");
        let likes = analysis.assets.outputs.iter().find(|output| output.name.starts_with("likes."));
        let likes = &likes.expect("the module of an island").name;
        assert!(kept.contains(likes.as_str()) && kept.contains("mappings"), "{likes} in {kept}");
        assert!(kept.contains("likes.tsx"), "{kept}");
        for output in &analysis.assets.outputs {
            let text = String::from_utf8_lossy(&output.plain);
            assert!(!output.name.contains(".map"), "{}", output.name);
            for part in ["sourceMappingURL", "mappings", ".tsx"] {
                assert!(!text.contains(part), "{part} in {}", output.name);
            }
        }
        assert_eq!(maps(&example(is_release)), None, "nobody asks for the errors");
    }
}
