//! The functions that check a value against a type (048 FR-002): the one that only says whether it is right makes no
//! object.

use std::collections::{BTreeSet, HashMap};

use rtc_analysis::parallel::Here;
use rtc_analysis::{Options, analyze};
use rtc_ir::inst::ConvertOp;
use rtc_ir::{Op, Type};
use rtc_syntax::parse::{FileKind, parse_file};
use rtc_types::{File, Linked, check, check_linked};

/// The native types.
const ENVIRONMENT: &str = include_str!("../../rt-project/templates/new/rt-env.d.ts");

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

const NATIVES: &str = "export declare function fromTexts<T>(
  texts: (name: string) => unknown,
  number: (text: string) => number | null,
  whole: (text: string, bits: number) => number | null,
  parts: string[],
  refine: (name: string, value: unknown) => string | null,
): T | null;
";

/// The functions of the runtime take the whole part of a `number`, and an integer of fewer bits goes as it is.
#[test]
fn a_function_of_the_runtime_takes_a_native_integer_for_a_number() {
    let native = "export declare function requestAnswer(
  id: number, status: number, type: string, headers: string[], body: string,
): void;
";
    let text = "import { requestAnswer } from \"./native.ts\";
export function run(status: i32, small: u8): void {
  requestAnswer(1, status, \"\", [], \"\");
  requestAnswer(1, small, \"\", [], \"\");
}
";
    let files = [File { name: "main.ts", text }, File { name: "rt:web/native.ts", text: native }];
    let imports = [HashMap::from([("./native.ts".to_owned(), 1)]), HashMap::new()];
    let linked = files.into_iter().zip(imports).map(|(file, imports)| {
        let module = parse_file(file.text.as_bytes(), FileKind::Ts).program;
        Linked { file, module, imports }
    });
    let checked = check_linked(linked.collect(), ENVIRONMENT).link();
    assert_eq!(checked.diagnostics, []);
    let handlers = vec![(0, "run".to_owned())];
    let analysis = analyze(&checked.program, &Options { handlers, ..Default::default() }, &Here);
    let lowered = rtc_lower::lower(analysis, &files, rtc_lower::Options::default());
    assert_eq!(lowered.unsupported.into_iter().map(|one| one.what).collect::<Vec<_>>(), [""; 0]);
    let functions = lowered.program.modules.iter().flat_map(|module| &module.functions);
    let insts = functions.flat_map(|function| &function.blocks).flat_map(|block| &block.insts);
    let ops: Vec<&Op> = insts.map(|inst| &inst.op).collect();
    let calls =
        ops.iter().filter(|op| matches!(op, Op::CallRuntime { function, .. } if function == "rt_request_answer"));
    assert_eq!(calls.count(), 2, "{ops:?}");
    let widened = |wanted| ops.iter().any(|op| matches!(op, Op::Convert { op, ty: Type::I64, .. } if *op == wanted));
    assert!(widened(ConvertOp::Sext) && widened(ConvertOp::Uext), "{ops:?}");
}

/// What the lowering says of a call that makes a `ty` from texts.
fn from_texts(ty: &str) -> Vec<String> {
    let text = format!(
        "import {{ fromTexts }} from \"./native.ts\";\ninterface Point {{ x: number }}\n\
         export function run(parts: string[]): boolean {{\n  const none = (): null => null;\n  \
         return fromTexts<{ty}>(none, none, none, parts, none) === null;\n}}\n"
    );
    let files = [File { name: "rt:texts/mod.ts", text: &text }, File { name: "rt:texts/native.ts", text: NATIVES }];
    let checked = check(&files).link();
    assert_eq!(checked.diagnostics, []);
    let handlers = vec![(0, "run".to_owned())];
    let analysis = analyze(&checked.program, &Options { handlers, ..Default::default() }, &Here);
    let lowered = rtc_lower::lower(analysis, &files, rtc_lower::Options::default());
    lowered.unsupported.into_iter().map(|one| one.what).collect()
}

/// The check of the project names the type and where it is asked for (`text_types` of `rt-project`), so the lowering only
/// has to finish: its validator finds every text wrong.
#[test]
fn a_type_that_no_text_gives_is_left_to_the_check_of_the_project() {
    for ty in ["{ at: Point }", "{ rows: string[][] }"] {
        assert_eq!(from_texts(ty), [""; 0], "{ty}");
    }
    assert_eq!(from_texts("string"), ["a value of texts that is no object"]);
}
