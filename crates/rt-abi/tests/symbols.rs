//! The exported symbols are those of the contract (010 SC-002): the entry points of `contracts/api-rt-abi.md`, all of
//! them and no other. The engine defines `rt_need_preempt` (D-057).

use std::collections::BTreeSet;
use std::path::Path;

use rt_abi::entry::entry_points;

const ENGINE: &str = "rt_need_preempt";

fn read(path: &str) -> String {
    std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(path)).expect("a file of the repository")
}

/// The headings of the contract that name a function.
fn contract() -> BTreeSet<String> {
    let text = read("../../specs/010-abi-and-values/contracts/api-rt-abi.md");
    text.lines().filter_map(|line| line.strip_prefix("### `")?.strip_suffix('`').map(str::to_owned)).collect()
}

#[test]
fn the_entry_points_are_those_of_the_contract() {
    let mut defined: BTreeSet<String> = entry_points().iter().map(|(name, _)| (*name).to_owned()).collect();
    assert_eq!(defined.len(), entry_points().len(), "no name twice");
    assert!(defined.insert(ENGINE.to_owned()), "the engine defines it, not this crate");
    assert_eq!(defined, contract());
}

/// The name in a function signature.
fn function_name(line: &str) -> Option<&str> {
    line.split("fn ").nth(1)?.split('(').next()
}

#[test]
fn no_other_function_is_exported() {
    let mut exported = BTreeSet::new();
    for entry in std::fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("src")).expect("the sources") {
        let text = std::fs::read_to_string(entry.expect("a source").path()).expect("a source");
        let lines: Vec<&str> = text.lines().collect();
        for (at, line) in lines.iter().enumerate() {
            let follows = |marker: &str| line.trim() == marker;
            if follows("#[unsafe(no_mangle)]") || follows("throwing! {") {
                let name = lines[at + 1..].iter().find_map(|line| function_name(line)).expect("a function");
                exported.insert(name.to_owned());
            }
        }
    }
    // The macro that writes the functions of `throwing!`.
    assert!(exported.remove("$name"));
    let defined: BTreeSet<String> = entry_points().iter().map(|(name, _)| (*name).to_owned()).collect();
    assert_eq!(exported, defined);
}

macro_rules! linked {
    ($($name:ident),*) => {{
        unsafe extern "C" {
            $(fn $name();)*
        }
        [$((stringify!($name), $name as *const ())),*]
    }};
}

#[test]
fn compiled_code_links_with_each_name() {
    let linked = linked!(
        rt_alloc_heap,
        rt_alloc_arena,
        rt_alloc_array,
        rt_array_grow,
        rt_write_barrier,
        rt_string_from_utf8,
        rt_string_concat,
        rt_string_compare,
        rt_string_utf16_index,
        rt_number_to_string,
        rt_string_to_number,
        rt_bigint_binary,
        rt_bigint_unary,
        rt_bigint_compare,
        rt_bigint_to_string,
        rt_throw,
        rt_catch,
        rt_personality,
        rt_error_capture,
        rt_preempt_yield,
        rt_promise_new,
        rt_promise_resolve,
        rt_promise_reject,
        rt_await,
        rt_microtask_enqueue,
        rt_checked_cast_fail,
        rt_null_assertion_fail,
        rt_overflow_fail,
        rt_index_gap_fail,
        rt_tdz_fail,
        rt_arena_violation
    );
    assert_eq!(linked, entry_points());
}
