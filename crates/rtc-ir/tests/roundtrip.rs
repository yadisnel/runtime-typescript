//! Property tests of the text format (009 T001, FR-002): printing a module and parsing the text gives the module back,
//! and printing that gives the same text.

mod support;

use rtc_ir::parser::parse;
use rtc_ir::printer::print;
use rtc_ir::{BlockId, Edge, Value};
use support::{Gen, OPS};

#[test]
fn random_modules_round_trip() {
    for seed in 0..2_000 {
        let module = Gen::new(seed).module();
        let text = print(&module);
        let parsed = parse(&text).unwrap_or_else(|e| panic!("seed {seed}: {e}\n{text}"));
        assert_eq!(parsed, module, "seed {seed}\n{text}");
        assert_eq!(print(&parsed), text, "seed {seed}");
    }
}

#[test]
fn every_instruction_round_trips() {
    for which in 0..OPS {
        for seed in 0..200 {
            let module = Gen::module_of(Gen::new(seed).op(which));
            let text = print(&module);
            assert_eq!(parse(&text).as_ref(), Ok(&module), "instruction {which}, seed {seed}\n{text}");
        }
    }
}

/// The example of `contracts/ir-text-format.md`.
fn contract_example() -> String {
    let contract = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../specs/009-ir-and-lowering/contracts/ir-text-format.md");
    let text = std::fs::read_to_string(contract).expect("the contract");
    let (_, rest) = text.split_once("```text\n").expect("an example");
    rest.split_once("```").expect("the end of the example").0.to_owned()
}

#[test]
fn the_example_of_the_contract_prints_as_it_is_written() {
    let example = contract_example();
    let module = parse(&example).expect("the example parses");
    assert_eq!(print(&module), example);
    assert_eq!(module.functions[0].blocks.len(), 5);
}

#[test]
fn comments_and_spaces_do_not_count() {
    let example = contract_example();
    let spaced = example.replace('\n', " ; note\n\n").replace(", ", " ,\t");
    assert_eq!(parse(&spaced), parse(&example));
}

#[test]
fn mapping_the_uses_of_an_instruction_reaches_every_one() {
    for which in 0..OPS {
        for seed in 0..50 {
            let mut inst = Gen::module_of(Gen::new(seed).op(which)).functions[0].blocks[0].insts[0].clone();
            inst.unwind = Some(Edge { block: BlockId(1), args: vec![Value(7)] });
            let expected: Vec<Value> = inst.uses().iter().map(|v| Value(v.0 + 1000)).collect();
            inst.map_uses(&|v| Value(v.0 + 1000));
            assert_eq!(inst.uses(), expected, "{inst:?}");
        }
    }
}
