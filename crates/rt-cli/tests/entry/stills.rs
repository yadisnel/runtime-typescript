//! The pages that a build makes, from the files of a project to the section of the executable. The
//! functions of the build run in a process of their own, which is this executable, without the confinement of `rt
//! build`: that one is of Linux.

use std::collections::BTreeSet;
use std::fs;
use std::io::{Read as _, Write as _};
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use rt_cli::stills;
use rt_project::analysis::{Analysis, analyse_with};
use rt_project::assets::Making;
use rt_project::disk::Disk;
use rt_project::pool::{Threads, deep};
use rt_project::project::Project;
use rt_std_assets::pages::Page;
use rtc_assets::image::Kept;
use rtc_codegen_common::backend::{BuildMode, CodegenOptions};
use rtc_codegen_cranelift::Cranelift;
use rtc_comptime::build::{Build, Package, Refused, Why};
use rtc_comptime::wire::{Request, answer_of};
use rtc_comptime::worker::{Answer, HOST, Reason, give, run};
use rtc_comptime::world::Read;
use rtc_driver::Driver;
use rtc_lower::Evaluated;
use rtc_types::APPLICATION;

const EVALUATE: &str = "--evaluate";
const HEAP: u64 = 256 << 20;
const MANIFEST: &str =
    "[package]\nname = \"app\"\nversion = \"1.0.0\"\n\n[observability]\nmetrics = false\ntraces = false\n";
const SITE: &str = "\n[build]\nsite = \"https://shop.example\"\n";

const HOME: &str = "import type { Ctx } from \"rt:http\";
import type { JSX } from \"rt:ui\";
export const prerender = true;
export default function Home(props: { ctx: Ctx }): JSX.Element {
  return <main><h1>Home</h1><a href={props.ctx.url.href}>here</a></main>;
}
";
const POST: &str = "import type { Ctx } from \"rt:http\";
import type { JSX } from \"rt:ui\";
export const revalidate = \"10m\";
export async function paths(): Promise<{ slug: string }[]> {
  return [{ slug: \"first\" }, { slug: \"a b\" }];
}
let made = 0;
export default async function Post(props: { ctx: Ctx<{ slug: string }> }): Promise<JSX.Element> {
  await Promise.resolve();
  made += 1;
  return <h1>Post {made} {props.ctx.params.slug}</h1>;
}
";
/// One that is of each request, which the build does not make.
const NOW: &str = "import type { Ctx } from \"rt:http\";
import type { JSX } from \"rt:ui\";
export default function Now(props: { ctx: Ctx }): JSX.Element {
  return <h1>{props.ctx.headers.get(\"host\") ?? \"\"}</h1>;
}
";
const COOKIES: &str = "import type { Ctx } from \"rt:http\";
import type { JSX } from \"rt:ui\";
export const prerender = true;
export default function Mine(props: { ctx: Ctx }): JSX.Element {
  return <h1>{props.ctx.cookies.get(\"name\") ?? \"\"}</h1>;
}
";

const LAYOUT: &str = "import type { Layout } from \"rt:ui\";
export const serviceWorker = { precache: \"pages\", offline: \"/offline\" };
const Root: Layout = (props) => <html><body>{props.children}</body></html>;
export default Root;
";
const OFFLINE: &str = "export const prerender = true;
export default function Offline() {
  return <h1>There is no network</h1>;
}
";

/// No build came before.
struct Nothing;

impl Kept for Nothing {
    fn read(&self, _: &str) -> Option<Vec<u8>> {
        None
    }

    fn write(&self, _: &str, _: &[u8]) {}
}

/// The folder of a project, removed at the end.
struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        // What is left goes with the folder of the temporary files.
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A project with `files`, and the settings `more`.
fn project(name: &str, more: &str, files: &[(&str, &str)]) -> (Folder, Project) {
    let folder = Folder(std::env::temp_dir().join(format!("rt-stills-{}-{name}", std::process::id())));
    for (path, text) in [("rt.toml", &*format!("{MANIFEST}{more}"))].iter().chain(files) {
        let path = folder.0.join(path);
        fs::create_dir_all(path.parent().expect("a folder")).expect("the folder");
        fs::write(path, text).expect("the file");
    }
    let project = Project::find(&folder.0, None).unwrap_or_else(|error| panic!("{}", error.text()));
    (folder, project)
}

fn analysed(project: &Project) -> Analysis {
    let making = Making::Files { kept: &Nothing, cdn: None, is_static: false, is_release: false };
    let analysis = analyse_with(project, &[], (Threads(1), making), &Disk);
    let analysis = analysis.unwrap_or_else(|error| panic!("{}", error.text()));
    assert!(analysis.found.is_empty(), "{:?}", analysis.found);
    Analysis { checked: analysis.checked.link(), ..analysis }
}

/// What stops a build, and what it says.
type Stopped = (Reason, String);

/// The section with the pages of `project`, or what stops the build with the place of the export that asks for them.
fn built(project: &Project) -> Result<&'static [u8], Stopped> {
    built_reading(project, &[]).map(|(section, _)| section)
}

/// The same when the project declares the files of `patterns`, and what the pages read.
fn built_reading(project: &Project, patterns: &[&str]) -> Result<(&'static [u8], Vec<Read>), Stopped> {
    let analysis = &analysed(project);
    let options = CodegenOptions::new(HOST, BuildMode::Development);
    let driver = Driver {
        backend: &Cranelift,
        store: None,
        shared: &[],
        options: &options,
        toolchain: "",
        coverage: false,
        kept: None,
    };
    let names = analysis.names();
    let pages = stills::routes(analysis);
    let lowered = driver.lower_with_pages(&analysis.checked.program, &analysis.files(&names), (Vec::new(), &pages));
    let mut lowered = lowered.unwrap_or_else(|error| panic!("{error:?}"));
    // The places, the hosts and the routes of the router.
    let is_table = |call: &&Evaluated| call.start.is_none() && call.function.starts_with(APPLICATION);
    assert_eq!(lowered.evaluated.iter().filter(is_table).count(), 3, "{:?}", lowered.evaluated);
    let package = Package {
        root: project.folder.clone(),
        patterns: patterns.iter().map(|pattern| (*pattern).to_owned()).collect(),
        files: analysis.checked.program.modules.iter().map(|module| module.file).collect::<BTreeSet<_>>(),
    };
    let build = Build {
        packages: &[package],
        store: None,
        toolchain: "1",
        heap: HEAP,
        time: None,
        locales: &[],
        run: &evaluated,
        schema: &|_, _| Err("no schema".to_owned()),
    };
    let ran = build.resolve(&mut lowered.program, &lowered.evaluated).map_err(|refused| {
        let Refused { node, why } = refused;
        let Why::Failed(reason) = why else { panic!("{why:?}") };
        let text = &analysis.sources[analysis.typed[node.file]].text;
        (reason, text[node.lo as usize - 1..node.hi as usize - 1].to_owned())
    })?;
    // What makes the pages and the tables in the build is not of the program.
    let functions = lowered.program.modules.iter().flat_map(|module| &module.functions);
    let is_of_build = |name: &&str| ["#start$", "#take$", "#@comptime"].iter().any(|part| name.contains(part));
    let left: Vec<&str> = functions.map(|f| &*f.name).filter(is_of_build).collect();
    assert_eq!(left, [""; 0]);
    let pages = stills::made(analysis, ran.iter().flat_map(|ran| &ran.pages)).expect("the pages");
    let section = stills::section(pages).expect("a section").leak();
    Ok((section, ran.into_iter().flat_map(|ran| ran.reads).collect()))
}

/// The answer of a process of its own to `request`.
fn evaluated(request: &Request) -> Answer {
    let mut command = Command::new(std::env::current_exe().expect("this program"));
    command.current_dir(&request.world.root);
    let mut child = command.arg(EVALUATE).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().expect("a process");
    child.stdin.take().expect("its input").write_all(&request.encode()).expect("a reader");
    let output = child.wait_with_output().expect("its end");
    let answer = answer_of(&output.stdout);
    answer.unwrap_or_else(|| panic!("{:?}: {}", output.status, String::from_utf8_lossy(&output.stdout)))
}

fn evaluate() {
    let mut bytes = Vec::new();
    std::io::stdin().read_to_end(&mut bytes).expect("a request");
    give(&deep(|| run(Request::decode(&bytes).expect("a request"), &Cranelift))).expect("a reader");
}

fn text(section: &'static [u8], path: &str) -> String {
    let page = Page::find(section, path).unwrap_or_else(|| panic!("no page at {path}"));
    let plain = String::from_utf8(page.plain.to_vec()).expect("a text");
    if let Some(gzip) = &page.gzip {
        assert_eq!(rt_deflate::gzip::decompress(gzip).expect("a gzip"), plain.as_bytes());
    }
    plain
}

fn a_build_makes_the_pages_that_ask_for_it() {
    let files = [("src/routes/index.tsx", HOME), ("src/routes/posts/[slug].tsx", POST), ("src/routes/now.tsx", NOW)];
    let (_folder, project) = project("pages", SITE, &files);
    let section = built(&project).unwrap_or_else(|(reason, _)| panic!("{reason:?}"));
    let home = text(section, "/");
    assert!(home.contains("<a href=\"https://shop.example/\">here</a>"), "{home}");
    assert!(!home.contains("nonce="), "{home}");
    // The variable of the module starts with the value of its declaration, and the pages are made in their order.
    assert!(text(section, "/posts/first").contains("<h1>Post 1 first</h1>"));
    assert!(text(section, "/posts/a%20b").contains("<h1>Post 2 a b</h1>"));
    assert_eq!(Page::find(section, "/now"), None);
    assert_eq!(Page::find(section, "/posts/other"), None);
}

fn a_project_without_them_has_no_section() {
    let (_folder, project) = project("none", "", &[("src/routes/index.tsx", NOW)]);
    assert_eq!(built(&project), Ok([].as_slice()));
}

fn a_page_that_cannot_be_made_stops_the_build() {
    let (_folder, cookies) = project("cookies", SITE, &[("src/routes/index.tsx", COOKIES)]);
    let (reason, place) = built(&cookies).expect_err("an error");
    assert!(format!("{reason:?}").contains("ctx.cookies"), "{reason:?}");
    assert_eq!(place, "prerender");
    let (_folder, nowhere) = project("nowhere", "", &[("src/routes/index.tsx", HOME)]);
    let (reason, _) = built(&nowhere).expect_err("an error");
    assert!(format!("{reason:?}").contains("build.site"), "{reason:?}");
}

/// A page of files of the project: the text of one, and whether another one is there.
const FILES: &str = "import { exists, readText } from \"rt:fs\";
import type { JSX } from \"rt:ui\";
export const prerender = true;
export default async function Files(): Promise<JSX.Element> {
  const isThere = await exists(\"data/b.txt\");
  return <h1>{await readText(\"data/a.txt\")} {isThere ? \"yes\" : \"no\"}</h1>;
}
";
/// One that asks for what each machine has of its own.
const FOLDER: &str = "import { stat } from \"rt:fs\";
import type { JSX } from \"rt:ui\";
export const prerender = true;
export default async function Folder(): Promise<JSX.Element> {
  return <h1>{`${(await stat(\"data/a.txt\")).ino}`}</h1>;
}
";

fn a_page_is_made_again_when_a_file_that_it_read_changes() {
    let files = [("src/routes/index.tsx", FILES), ("data/a.txt", "one")];
    let (_folder, project) = project("files", SITE, &files);
    let (section, reads) = built_reading(&project, &["data/*.txt"]).unwrap_or_else(|(reason, _)| panic!("{reason:?}"));
    assert!(text(section, "/").contains("<h1>one no</h1>"), "{}", text(section, "/"));
    let read = |path: &str, is_folder, hash| Read { path: path.to_owned(), is_folder, hash };
    let one = read("data/a.txt", false, Some(rt_blake3::hash(b"one")));
    // What comes to be at a path that had nothing may be a file or a folder.
    assert_eq!(reads, [one, read("data/b.txt", false, None), read("data/b.txt", true, None)]);
}

fn a_page_has_nothing_that_only_this_machine_knows() {
    let (_folder, project) = project("machine", SITE, &[("src/routes/index.tsx", FOLDER), ("data/a.txt", "one")]);
    let (reason, _) = built_reading(&project, &["data/*.txt"]).expect_err("an error");
    assert!(format!("{reason:?}").contains("data/a.txt"), "{reason:?}");
}

fn a_build_writes_the_service_worker_with_the_pages_that_it_made() {
    let files = [
        ("src/routes/_layout.tsx", LAYOUT),
        ("src/routes/index.tsx", HOME),
        ("src/routes/offline.tsx", OFFLINE),
        ("src/routes/now.tsx", NOW),
    ];
    let (_folder, project) = project("worker", SITE, &files);
    let section = built(&project).unwrap_or_else(|(reason, _)| panic!("{reason:?}"));
    let worker = text(section, "/sw.js");
    assert!(worker.contains("files: [], pages: [\"/\", \"/offline\"], offline: \"/offline\" };\n"), "{worker}");
    assert!(worker.contains("addEventListener(\"install\""), "{worker}");
    assert!(!worker.contains("import "), "{worker}");
    let home = text(section, "/");
    let script = "<script>addEventListener(\"load\",()=>{navigator.serviceWorker?.register(\"/sw.js\")";
    assert!(home.contains(script), "{home}");
}

/// Puts the standard library of the repository where a program in this folder looks for it.
fn install() {
    let program = std::env::current_exe().and_then(fs::canonicalize).expect("this program");
    let library = program.ancestors().nth(2).expect("the folder of the build").join("std");
    if !library.exists() {
        let made = symlink(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../std"), &library);
        assert!(made.is_ok() || library.exists(), "{made:?}");
    }
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some(EVALUATE) {
        return evaluate();
    }
    install();
    // The commands of rt build with the same stack.
    deep(|| {
        a_build_makes_the_pages_that_ask_for_it();
        a_project_without_them_has_no_section();
        a_page_that_cannot_be_made_stops_the_build();
        a_page_is_made_again_when_a_file_that_it_read_changes();
        a_page_has_nothing_that_only_this_machine_knows();
        a_build_writes_the_service_worker_with_the_pages_that_it_made();
    });
}
