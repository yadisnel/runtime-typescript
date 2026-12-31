//! The IR does not depend on the threads that lower the modules, nor on the module that is lowered first.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use rtc_analysis::analyze;
use rtc_analysis::parallel::{Here, Workers};
use rtc_lower::{Lowered, Options, async_sm, frames, inline, lower_with, preempt};
use rtc_types::{File, check};

/// A thread for each piece, the last piece first.
struct Apart;

impl Workers for Apart {
    fn each(&self, count: usize, work: &(dyn Fn(usize) + Sync)) {
        thread::scope(|scope| {
            for piece in (0..count).rev() {
                let thread = thread::Builder::new().stack_size(64 << 20);
                thread.spawn_scoped(scope, move || work(piece)).expect("a thread");
            }
        });
    }
}

/// The last piece first, in the calling thread.
struct Backwards;

impl Workers for Backwards {
    fn each(&self, count: usize, work: &(dyn Fn(usize) + Sync)) {
        (0..count).rev().for_each(work);
    }
}

/// A few threads, which take the next piece when they end one.
struct Few;

impl Workers for Few {
    fn each(&self, count: usize, work: &(dyn Fn(usize) + Sync)) {
        let next = AtomicUsize::new(0);
        let take = || {
            while let Some(piece) = Some(next.fetch_add(1, Ordering::Relaxed)).filter(|piece| *piece < count) {
                work(piece);
            }
        };
        thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(take);
            }
        });
    }
}

fn files(text: &str) -> Vec<(String, String)> {
    let parts = text.split("// @filename: ").skip(1).filter_map(|part| part.split_once('\n'));
    let parts: Vec<_> = parts.map(|(name, text)| (name.trim().to_owned(), text.to_owned())).collect();
    if parts.is_empty() { vec![("main.ts".to_owned(), text.to_owned())] } else { parts }
}

fn lowered(text: &str, release: bool, workers: &dyn Workers) -> Lowered {
    let parts = files(text);
    let inputs: Vec<File<'_>> = parts.iter().map(|(name, text)| File { name, text }).collect();
    let checked = check(&inputs).link();
    assert_eq!(checked.diagnostics, []);
    let main = parts.iter().position(|(name, _)| name == "main.ts").expect("a main.ts");
    let handlers = vec![(main, "run".to_owned())];
    let analysis = analyze(&checked.program, &rtc_analysis::Options { handlers, ..Default::default() }, &Here);
    lower_with(analysis, &inputs, Options { release, ..Options::default() }, (&[], workers))
}

fn printed(lowered: &Lowered) -> Vec<String> {
    lowered.program.modules.iter().map(rtc_ir::printer::print).collect()
}

fn assert_same(name: &str, text: &str) {
    for release in [false, true] {
        assert_same_build(&format!("{name}, release {release}"), text, release);
    }
}

fn assert_same_build(name: &str, text: &str, release: bool) {
    let expected = lowered(text, release, &Here);
    let workers: [&dyn Workers; 2] = [&Backwards, &Apart];
    for workers in workers {
        let given = lowered(text, release, workers);
        assert_eq!(printed(&given), printed(&expected), "{name}");
        assert_eq!(given.unsupported, expected.unsupported, "{name}");
        assert_eq!(given.inlined, expected.inlined, "{name}");
    }
    assert_same_passes(name, &expected);
}

/// The IR of the program after the passes that `workers` make.
fn passed(lowered: &Lowered, workers: &dyn Workers) -> Vec<String> {
    let mut lowered = lowered.clone();
    inline::run_with(&mut lowered.program, &lowered.inlined, workers);
    frames::run_with(&mut lowered.program, workers);
    async_sm::split_with(&mut lowered.program, workers);
    preempt::add_with(&mut lowered.program, workers);
    printed(&lowered)
}

fn assert_same_passes(name: &str, lowered: &Lowered) {
    let expected = passed(lowered, &Here);
    let workers: [&dyn Workers; 2] = [&Backwards, &Few];
    for workers in workers {
        assert_eq!(passed(lowered, workers), expected, "{name}, after the passes");
    }
}

#[test]
fn every_program_has_one_ir() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../rtc-tests/lower");
    let entries = std::fs::read_dir(folder).expect("the corpus").map(|entry| entry.expect("an entry").path());
    let mut programs: Vec<PathBuf> = entries.filter(|path| path.extension().is_some_and(|e| e == "ts")).collect();
    programs.sort();
    assert!(!programs.is_empty());
    for path in programs {
        let text = std::fs::read_to_string(&path).expect("a program");
        assert_same(&path.display().to_string(), &text);
    }
}

/// Two modules that open the same generic type, one of which names itself, and a third one that gives a value of the
/// first to the second.
const SEVERAL: &str = r#"// @filename: lazy.ts
export interface Lazy<T> {
  (): T | Lazy<T>;
}

export type Tree<T> = readonly (T | Tree<T>)[];

export function depth<T>(tree: Tree<T>, isLeaf: (value: T | Tree<T>) => value is T): number {
  let most = 0;
  for (const part of tree) {
    if (!isLeaf(part)) {
      most = Math.max(most, depth(part, isLeaf));
    }
  }
  return most + 1;
}
// @filename: made.ts
import type { Lazy, Tree } from "./lazy.ts";

export const tree: Tree<number> = [1, [2, [3]]];
export const later: Lazy<number> = () => () => 7;
// @filename: read.ts
import { depth, type Lazy, type Tree } from "./lazy.ts";

export function shown(tree: Tree<number>, later: Lazy<number>): string {
  const value = later();
  const last = typeof value === "number" ? value : value();
  return `${depth(tree, (part) => typeof part === "number")} ${typeof last}`;
}
// @filename: main.ts
import { later, tree } from "./made.ts";
import { shown } from "./read.ts";

export function run(): string {
  return shown(tree, later);
}
"#;

#[test]
fn a_type_that_names_itself_has_one_shape_in_every_module() {
    assert_same("several modules", SEVERAL);
    let modules = printed(&lowered(SEVERAL, false, &Apart));
    let names = |module: &String| -> Vec<String> {
        let mut found: Vec<String> =
            module.split("@recursive.").skip(1).map(|rest| rest.chars().take(16).collect()).collect();
        found.sort();
        found.dedup();
        found
    };
    let all: Vec<Vec<String>> = modules.iter().map(names).filter(|names| !names.is_empty()).collect();
    assert!(all.len() > 1, "several modules have such a shape");
    assert!(all.iter().skip(1).all(|names| names.iter().any(|name| all[0].contains(name))), "{all:?}");
}
