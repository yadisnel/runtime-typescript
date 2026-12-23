//! The functions that check a value against a type (048 FR-002): the one that only says whether it is right makes no
//! object.

use std::collections::BTreeSet;

use rtc_analysis::parallel::Here;
use rtc_analysis::{Options, analyze};
use rtc_ir::Op;
use rtc_types::{File, check};

#[test]
fn a_check_that_only_tells_whether_a_value_is_right_makes_no_object() {
    let text = "interface Item { id: number; name: string; tags: string[]; at: [number, boolean]; kind: \"a\" | 1 | null }\n\
                interface Order { items: Item[]; next?: Order }\n\
                function isOrder(value: unknown): value is Order {\n  return typeof value === \"object\";\n}\n\
                export function run(value: unknown): number {\n  return isOrder(value) ? value.items.length : 0;\n}\n";
    let files = [File { name: "main.ts", text }];
    let checked = check(&files).link();
    assert_eq!(checked.diagnostics, []);
    let handlers = vec![(0, "run".to_owned())];
    let analysis = analyze(&checked.program, &Options { handlers, ..Default::default() }, &Here);
    let lowered = rtc_lower::lower(analysis, &files, rtc_lower::Options::default());
    assert_eq!(lowered.unsupported, []);
    let functions = lowered.program.modules.iter().flat_map(|module| &module.functions);
    let validators: Vec<_> = functions.filter(|function| function.name.contains("#@valid")).collect();
    // The order, its list of items, an item, its list of texts, its pair and its union.
    assert_eq!(validators.len(), 6, "{:?}", validators.iter().map(|f| &f.name).collect::<Vec<_>>());
    let insts = validators.iter().flat_map(|function| &function.blocks).flat_map(|block| &block.insts);
    let mut called = BTreeSet::new();
    for inst in insts {
        assert!(!matches!(inst.op, Op::Alloc { .. } | Op::MakeClosure { .. }), "{:?}", inst.op);
        if let Op::CallRuntime { function, .. } = &inst.op {
            called.insert(function.clone());
        }
    }
    // `rt_unknown_list` gives back an array of `unknown`, as those of `JSON.parse` are; only a typed one is copied.
    let names: Vec<&str> = called.iter().map(String::as_str).collect();
    assert_eq!(names, ["rt_unknown_list", "rt_value_is_array"]);
}
