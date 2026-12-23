//! `for…of` over the collections of `std` makes no iterator (009 FR-007, `contracts/cursors.md`).

use rtc_analysis::analyze;
use rtc_analysis::parallel::Here;
use rtc_lower::{Options, lower};
use rtc_types::{File, check};

/// The IR of the module of a function `f` with the parameters `params` and the body `body`, after `before`.
fn lowered(before: &str, params: &str, body: &str) -> String {
    let text = format!("{before}\nexport function f({params}): void {{\n{body}\n}}\n");
    let files = [File { name: "main.ts", text: &text }];
    let program = check(&files).link().program;
    let handlers = vec![(0, "f".to_owned())];
    let analysis = analyze(&program, &rtc_analysis::Options { handlers, ..Default::default() }, &Here);
    let lowered = lower(analysis, &files, Options::default());
    assert_eq!(lowered.unsupported, [], "{text}");
    let main = lowered.program.modules.iter().find(|module| module.name == "main.ts").expect("the module");
    let functions: Vec<_> = main.functions.iter().filter(|f| f.name.contains("#f")).collect();
    format!("{functions:?}")
}

#[test]
fn a_collection_gives_its_values_without_an_iterator() {
    for (params, body) in [
        ("all: Set<string>", "for (const one of all) one.length;"),
        ("all: Map<string, number>", "for (const [name] of all) name.length;"),
        ("all: Uint8Array", "for (const one of all) one.toFixed();"),
        ("all: Set<string>", "const list = [...all]; list.length;"),
        ("all: Set<string> | Map<string, number>", "for (const one of all) typeof one;"),
    ] {
        let ir = lowered("new Set<string>(); new Map<string, number>(); new Uint8Array(1);", params, body);
        assert!(ir.contains("value$") && !ir.contains("[Symbol.iterator]"), "{params}: {ir}");
    }
}

#[test]
fn what_may_be_an_array_is_asked_for_its_iterator() {
    let ir = lowered("new Set<number>([1]);", "all: number[] | Set<number>", "for (const one of all) one.toFixed();");
    assert!(ir.contains("[Symbol.iterator]") && !ir.contains("value$"), "{ir}");
}

#[test]
fn a_class_with_its_own_iterator_is_asked_for_it() {
    let own =
        "class Own extends Set<number> { override *[Symbol.iterator](): SetIterator<number> { yield 1; } }\nnew Own();";
    for params in ["all: Own", "all: Set<number>"] {
        let ir = lowered(own, params, "for (const one of all) one.toFixed();");
        assert!(!ir.contains("value$"), "{params}: {ir}");
    }
}
