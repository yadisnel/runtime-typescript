//! With `RT_STD_COVERAGE=<folder>`, the programs count what they go through of the standard library:
//!
//! - `<folder>/places/` has a file for each module with its places. Its first line is the name of the module, and each
//!   of the others is `s <number> <byte>` for a statement, `f <number> <byte> <name>` for a function, or `b <byte>
//!   <numbers…>` for a branch with its ways.
//! - `<folder>/ran/` has a file for each program with a line for each module: its name and the numbers of the places
//!   that ran.
//!
//! `cargo xtask coverage` reads them. A program that aborts leaves nothing, and one with `// @covers` counts its own
//! modules instead.

use std::cell::RefCell;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use rtc_lower::coverage::{CountedModule, Coverage, Place};
use rtc_syntax::parse::{FileKind, parse_file};
use rtc_types::ir::Program;

const FOLDER: &str = "RT_STD_COVERAGE";

thread_local! {
    /// The modules of the library that the program of this process has.
    static MODULES: RefCell<Vec<CountedModule>> = const { RefCell::new(Vec::new()) };
}

fn folder() -> Option<PathBuf> {
    std::env::var_os(FOLDER).map(PathBuf::from)
}

pub fn is_asked() -> bool {
    folder().is_some()
}

/// Keeps the places of the library in `program` until [`write`].
pub fn keep(program: &Program) {
    MODULES.set(Coverage::of_library(program).modules);
}

/// How many statements of the module `name` ran, each one as many times as it did.
pub fn statements(name: &str) -> u64 {
    let counts = rt_abi::test_entry::counts();
    let count = |place: &Place| counts.get(place.number as usize).copied().unwrap_or(0);
    MODULES.with_borrow(|modules| {
        let module = modules.iter().find(|module| module.name == name).expect("a module of the program");
        module.statements.iter().map(count).sum()
    })
}

/// The text of the file with the places of `module`, whose numbers count from its first one.
fn listed(module: &CountedModule) -> String {
    let own = |place: &Place| place.number - module.start;
    let mut out = format!("{}\n", module.name);
    for place in &module.statements {
        writeln!(out, "s {} {}", own(place), place.at).expect("a text");
    }
    for function in &module.functions {
        writeln!(out, "f {} {} {}", own(&function.place), function.place.at, function.name).expect("a text");
    }
    for branch in &module.branches {
        write!(out, "b {}", branch.at).expect("a text");
        branch.ways.iter().for_each(|way| write!(out, " {}", own(way)).expect("a text"));
        out.push('\n');
    }
    out
}

/// A name that no other process has, not even one with the same number later.
fn own_name() -> String {
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).expect("a time after the epoch");
    format!("{}-{}", std::process::id(), now.as_nanos())
}

/// Writes the places of `module` in `folder` when no other process has.
fn write_places(folder: &Path, module: &CountedModule) {
    let to = folder.join(format!("{}.txt", module.name.replace([':', '/'], "_")));
    if to.exists() {
        return;
    }
    let part = folder.join(own_name());
    std::fs::write(&part, listed(module)).expect("the places of a module");
    std::fs::rename(&part, &to).expect("the places of a module");
}

/// The line of a module with the numbers of its places that ran; `end` is the first number of the next module.
fn ran(module: &CountedModule, end: usize, counts: &[u64]) -> String {
    let start = module.start as usize;
    let own = counts.get(start..end.min(counts.len())).unwrap_or_default();
    let numbers = own.iter().enumerate().filter(|(_, count)| **count > 0).map(|(number, _)| number.to_string());
    let words: Vec<String> = std::iter::once(module.name.clone()).chain(numbers).collect();
    words.join(" ") + "\n"
}

/// Writes the places of the files of `library`, the folder of `std/`, that no program has: nothing of them ran.
pub fn write_others(library: &Path) {
    let Some(folder) = folder() else { return };
    let places = folder.join("places");
    std::fs::create_dir_all(&places).expect("the folder of the places");
    let mut folders = vec![library.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).expect("a folder of the library") {
            let path = entry.expect("an entry").path();
            let name = path.strip_prefix(library).expect("a file of the library").to_string_lossy().into_owned();
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            let kind = match path.extension().and_then(|extension| extension.to_str()) {
                Some("ts") if !name.ends_with(".d.ts") => FileKind::Ts,
                Some("tsx") => FileKind::Tsx,
                _ => continue,
            };
            let text = std::fs::read(&path).expect("a file of the library");
            let parsed = parse_file(&text, kind).program.expect("a file without errors of syntax");
            write_places(&places, &CountedModule::of(&format!("rt:{name}"), &parsed, 0));
        }
    }
}

/// Writes what the program has gone through of the library. A second call has nothing left to write.
pub fn write() {
    let modules = MODULES.take();
    let Some(folder) = folder().filter(|_| !modules.is_empty()) else { return };
    let (places, run) = (folder.join("places"), folder.join("ran"));
    std::fs::create_dir_all(&places).expect("the folder of the places");
    std::fs::create_dir_all(&run).expect("the folder of what ran");
    let counts = rt_abi::test_entry::counts();
    let ends = modules.iter().skip(1).map(|next| next.start as usize).chain([counts.len()]);
    let text: String = modules.iter().zip(ends).map(|(module, end)| ran(module, end, &counts)).collect();
    for module in &modules {
        write_places(&places, module);
    }
    std::fs::write(run.join(own_name()), text).expect("what ran of the library");
}
