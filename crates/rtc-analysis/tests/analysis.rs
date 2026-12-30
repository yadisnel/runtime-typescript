//! The whole analysis: the same tables however it runs (008 T017, FR-013), the text of `--explain` (T018, FR-014),
//! and the shapes and integers of a program.

use std::path::Path;

use rtc_analysis::explain::explain;
use rtc_analysis::int_infer::Proof;
use rtc_analysis::parallel::Here;
use rtc_analysis::{Analysis, Options, analyze};
use rtc_types::ir::Program;
use rtc_types::{File, check};

mod support;
mod threads;

use support::program;
use threads::Threads;

/// Every table of the analysis, written out.
fn tables(analysis: &Analysis<'_>) -> Vec<String> {
    let shapes: Vec<String> = analysis.shapes.shapes.iter().map(|s| format!("{:?} {:?}", s.class, s.layout)).collect();
    vec![
        format!("{:?}", analysis.live),
        format!("{:?}", analysis.targets),
        format!("{:?} {:?}", analysis.mono.instances, analysis.mono.calls),
        format!("{shapes:?} {:?} {:?}", analysis.shapes.classes, analysis.shapes.literals),
        format!("{:?}", analysis.inlining),
        format!("{:?}", analysis.integers),
        format!("{:?}", analysis.escape),
        format!("{:?}", analysis.purity),
        format!("{:?}", analysis.buffers),
    ]
}

/// The modules of `examples/modules-200`.
fn modules_200() -> Vec<(String, String)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/modules-200/src");
    let mut files = Vec::new();
    let mut folders = vec![dir.clone()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).expect("a folder") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|e| e == "ts" || e == "tsx") {
                let name = path.strip_prefix(&dir).expect("inside").to_string_lossy().into_owned();
                files.push((name, std::fs::read_to_string(&path).expect("a module")));
            }
        }
    }
    files.sort();
    files
}

fn checked(files: &[(String, String)]) -> Program {
    let files: Vec<File<'_>> = files.iter().map(|(name, text)| File { name, text }).collect();
    check(&files).link().program
}

#[test]
fn two_runs_and_two_numbers_of_threads_give_the_same_tables() {
    let files = modules_200();
    let options = Options::default();
    let first = tables(&analyze(&checked(&files), &options, &Here));
    assert_eq!(first, tables(&analyze(&checked(&files), &options, &Here)));
    for threads in [2, 7] {
        assert_eq!(first, tables(&analyze(&checked(&files), &options, &Threads(threads))), "{threads} threads");
    }
}

#[test]
fn the_accepted_programs_of_the_strict_suite_are_analysed() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../rtc-tests/strict/accepted");
    let mut count = 0;
    for entry in std::fs::read_dir(dir).expect("the suite") {
        let path = entry.expect("an entry").path();
        if path.extension().is_some_and(|e| e == "ts") {
            let files = [("main.ts".to_owned(), std::fs::read_to_string(&path).expect("a program"))];
            let program = checked(&files);
            let analysis = analyze(&program, &Options::default(), &Here);
            assert!(!analysis.escape.functions.is_empty(), "{}", path.display());
            assert!(!explain(&analysis, 0, "main.ts", &files[0].1, None).is_empty(), "{}", path.display());
            count += 1;
        }
    }
    assert!(count > 40, "{count}");
}

const EXPLAINED: &str = "\
abstract class Shape { abstract area(): number }
class Circle extends Shape { constructor(readonly r: number) { super(); } area(): number { return this.r; } }
class Square extends Shape { area(): number { return 2; } }
const shapes: Shape[] = [new Circle(1), new Square()];
async function log(text: string): Promise<void> { void text; }
// The server calls it.
export function fetch(): number {
  const own = new Circle(2);
  const sums = shapes.map((s) => s.area() + own.area());
  void log(`${sums.length}`);
  return sums.length;
}
";

#[test]
fn a_line_is_explained_with_the_decision_and_the_reason_of_each_allocation_and_call() {
    let program = program(&[("main.ts", EXPLAINED)]);
    let options = Options { handlers: vec![(0, "fetch".to_owned())], ..Options::default() };
    let analysis = analyze(&program, &options, &Here);
    let at = |line| explain(&analysis, 0, "src/main.ts", EXPLAINED, Some(line));
    assert_eq!(
        at(8),
        concat!(
            "src/main.ts:8:15: call direct to the constructor of Circle: a static member, a constructor and super have one target; inlined: the function is small\n",
            "src/main.ts:8:15: instance in the arena: an object of its function holds it\n",
        )
    );
    assert_eq!(
        at(9),
        concat!(
            "src/main.ts:9:16: call direct to map: it is called by name; inlined: nothing else calls it\n",
            "src/main.ts:9:27: closure on the stack: nothing outside its function holds it\n",
            "src/main.ts:9:27: closure; inlined: a function of the library calls it for each element\n",
            "src/main.ts:9:34: call virtual through slot 0 to Circle.area, Square.area: the classes of the type implement it differently\n",
            "src/main.ts:9:45: call direct to Circle.area: the object is made by a new of its class; inlined: the function is small\n",
        )
    );
    assert_eq!(
        at(10),
        concat!(
            "src/main.ts:10:8: call direct to log: it is called by name; not inlined: it suspends\n",
            "src/main.ts:10:12: string on the heap: nothing waits for the promise that holds it\n",
        )
    );
    assert_eq!(at(11), "");
    assert_eq!(explain(&analysis, 99, "other.ts", EXPLAINED, None), "");
    let whole = explain(&analysis, 0, "src/main.ts", EXPLAINED, None);
    assert!(whole.contains(&at(9)), "{whole}");
}

const DECORATED: &str = "\
function kept(_value: unknown, _context: DecoratorContext): void {}
class Shop {
  @kept sell(count: number): number[] { return [count]; }
}
export function fetch(): number {
  const shop = new Shop();
  return shop.sell(1).length;
}
";

#[test]
fn a_class_with_decorators_is_explained_as_it_is_written() {
    let program = program(&[("main.ts", DECORATED)]);
    let options = Options { handlers: vec![(0, "fetch".to_owned())], ..Options::default() };
    let analysis = analyze(&program, &options, &Here);
    let whole = explain(&analysis, 0, "main.ts", DECORATED, None);
    assert!(whole.contains("main.ts:3:48: array "), "{whole}");
    assert!(whole.contains("main.ts:7:10: call direct to Shop.sell: "), "{whole}");
    let lines: Vec<&str> = whole.lines().filter_map(|line| line.split(':').nth(1)).collect();
    assert!(lines.iter().all(|line| ["3", "6", "7"].contains(line)), "{whole}");
    assert!(!whole.contains('$'), "{whole}");
}

#[test]
fn the_tables_agree_on_the_same_program() {
    let text = concat!(
        "interface Item { id: number; weight?: number }\nfunction make(id: number): Item { return { id }; }\n",
        "const small = { id: 1 };\nconst item: Item = small;\nitem.weight = 2;\n",
        "let text = \"\";\nfunction join(xs: string[]): string { let out = \"\"; for (let i = 0; i < xs.length; i++) { out += xs[i]; } return out; }\n",
        "text = join([\"a\"]);\nexport const shown = make(1).id + text.length;\n",
    );
    let program = program(&[("main.ts", text)]);
    let analysis = analyze(&program, &Options::default(), &Here);
    let optional = analysis.shapes.shapes.iter().filter(|s| s.layout.field("weight").is_some()).count();
    assert_eq!(optional, analysis.shapes.shapes.len(), "both literals have a place for weight");
    let proofs: Vec<(&str, Proof)> =
        analysis.integers.iter().map(|(s, p)| (program.symbols[*s].name.as_str(), *p)).collect();
    assert_eq!(proofs, [("i", Proof::Induction)]);
    assert_eq!(analysis.buffers.len(), 1);
}
