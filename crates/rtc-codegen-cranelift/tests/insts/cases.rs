//! The calls a file asks for: `; @f(1, 2.5, "a") = <text>` or `; @f(1) throws <code>`. A function made here calls each
//! one, catches what it throws and gives a string.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use rtc_ir::parser::parse;
use rtc_ir::{Initializers, Module, Program, Signature, Type};

use super::Test;

/// The start of the module of the cases. `Thrown` is an error as `rt-abi` lays it out, with the words of its cause.
const HEAD: &str = "module \"@cases\"\nfile \"cases\"\n\
    shape 0 Thrown { vtable: i64, presence: i64, name: str, message: str, tag: i64, first: i64, second: i64, code: str }\n";
const RUNTIME: &str = "runtime rt_string_concat(str, str, i8) -> str safepoint\n\
    runtime rt_integer_to_string(i64, i8) -> str safepoint\n\
    runtime rt_number_to_string(f64, i32, i8) -> str safepoint\n";
/// The text of an error before its code.
pub const THROWS: &str = "throws ";

pub fn read(text: &str) -> Test {
    let (asked, ir): (Vec<&str>, Vec<&str>) = text.lines().partition(|line| line.starts_with(';'));
    let module = parse(&ir.join("\n")).unwrap_or_else(|error| panic!("{error:?}"));
    let asked: Vec<&str> = asked.iter().map(|line| line.trim_start_matches([';', ' '])).collect();
    let calls: Vec<Call<'_>> = asked.iter().filter(|line| line.starts_with('@')).map(|line| Call::read(line)).collect();
    let expected = calls.iter().map(|call| (call.text.to_owned(), call.expected.clone())).collect();
    let cases = module_of(&module, &calls);
    Test { program: Program { modules: vec![module, cases], ..Program::default() }, expected, places: Vec::new() }
}

/// A call and the text it gives.
struct Call<'a> {
    text: &'a str,
    function: &'a str,
    args: Vec<&'a str>,
    expected: String,
}

impl<'a> Call<'a> {
    fn read(line: &'a str) -> Self {
        let (text, expected) = match line.split_once(" throws ") {
            Some((text, code)) => (text, format!("{THROWS}{code}")),
            None => line.split_once(" = ").map(|(text, value)| (text, value.to_owned())).expect("what the call gives"),
        };
        let (function, args) = text[1..].split_once('(').expect("the arguments");
        let args = args.strip_suffix(')').expect("the end of the arguments");
        Self { text, function, args: args.split(", ").filter(|arg| !arg.is_empty()).collect(), expected }
    }
}

/// The module with a function per call.
fn module_of(module: &Module, calls: &[Call<'_>]) -> Module {
    let mut text = HEAD.to_owned();
    let signature = |name: &str| module.signature_of(name).unwrap_or_else(|| panic!("there is no @{name}"));
    for name in calls.iter().map(|call| call.function).collect::<BTreeSet<_>>() {
        let Signature { params, ret, .. } = signature(name);
        let params: Vec<String> = params.iter().map(ToString::to_string).collect();
        let _ = writeln!(text, "declare @{name}({}) -> {ret}", params.join(", "));
    }
    text.push_str(RUNTIME);
    for (at, call) in calls.iter().enumerate() {
        text.push_str(&function(at, call, &signature(call.function)));
    }
    parse(&text).unwrap_or_else(|error| panic!("{error:?}\n{text}"))
}

/// The function of the call number `at`.
fn function(at: usize, call: &Call<'_>, signature: &Signature) -> String {
    let mut out = format!("\nfn @case.{at}() -> str span(cases:{}:1) {{\nblock0:\n", at + 1);
    let names: Vec<String> = (0..call.args.len()).map(|n| format!("v{n}")).collect();
    for ((name, arg), ty) in names.iter().zip(&call.args).zip(&signature.params) {
        let _ = match ty {
            Type::Str => writeln!(out, "    {name} = strconst {arg}"),
            Type::BigInt => writeln!(out, "    {name} = bigconst {arg}"),
            Type::F32 | Type::F64 => writeln!(out, "    {name} = fconst.{ty} {arg}"),
            _ => writeln!(out, "    {name} = iconst.{ty} {arg}"),
        };
    }
    let result = if signature.ret == Type::Void { "" } else { "v50 = " };
    let _ = writeln!(out, "    {result}call @{}({}) unwind block1", call.function, names.join(", "));
    out.push_str("    v60 = iconst.i8 0\n");
    out.push_str(&shown(&signature.ret));
    out + &caught(1, "code", 7)
}

/// The end of a block, which gives the text of `v50`, a value of type `ty`.
fn shown(ty: &Type) -> String {
    let (convert, value) = match ty {
        Type::F32 => ("    v52 = fext.f64 v50\n", "v52"),
        Type::I1 => ("    v52 = uext.i64 v50\n", "v52"),
        Type::I8 | Type::I16 | Type::I32 => ("    v52 = sext.i64 v50\n", "v52"),
        _ => ("", "v50"),
    };
    match ty {
        Type::Void => "    v61 = strconst \"done\"\n    return v61\n".to_owned(),
        Type::Str => "    return v50\n".to_owned(),
        Type::F32 | Type::F64 => format!(
            "{convert}    v53 = iconst.i32 10\n    v54 = call_runtime rt_number_to_string({value}, v53, v60)\n    \
             return v54\n"
        ),
        _ => format!("{convert}    v54 = call_runtime rt_integer_to_string({value}, v60)\n    return v54\n"),
    }
}

/// The block that gives the text of the error it receives: a word and the field `field`.
pub fn caught(block: u32, word: &str, field: u32) -> String {
    let word = if word == "code" { THROWS } else { "" };
    format!(
        "block{block}(v70: ptr):\n    v71 = cast.struct<0> v70\n    v72 = load_field v71, {field}\n    \
         v73 = strconst \"{word}\"\n    v74 = iconst.i8 0\n    \
         v75 = call_runtime rt_string_concat(v73, v72, v74)\n    return v75\n}}\n"
    )
}

/// The function of [`runner`] that initializes modules none of which waits: it gives the message of the error of one,
/// and an empty text when there is none.
pub const START: &str = "case.start";

/// The module that runs a lowered program: `@case.0` calls `@main.ts#run`, which gives a `ret`. When that is a promise,
/// `@case.0` gives the promise and `@case.0.settled` the text of its value or of its error. The harness runs
/// `initializers` before, outside the arena of the call: those that wait by themselves, and the others in [`START`].
pub fn runner(ret: &Type, initializers: &Initializers) -> Module {
    let start = match initializers {
        Initializers::Each(_) => format!(
            "fn @{START}() -> str span(cases:3:1) {{\nblock0:\n    v0 = call_runtime rt_program_init() unwind block1\n    \
             v9 = strconst \"\"\n    return v9\n{}\n",
            caught(1, "message", 3)
        ),
        Initializers::Waiting(_) => String::new(),
    };
    let head = format!(
        "{HEAD}declare @main.ts#run() -> {ret}\n{RUNTIME}runtime rt_program_init() -> ptr safepoint\n\n\
         {start}fn @case.0() -> {ret} span(cases:1:1) {{\nblock0:\n    \
         v0 = call @main.ts#run() unwind block1\n    return v0\n"
    );
    let text = match ret {
        Type::Promise(value) => format!(
            "{head}block1(v1: ptr):\n    v2 = promise_new.heap {value}\n    promise_reject v2, v1\n    return v2\n}}\n\n\
             fn @case.0.settled(v0: {ret}) -> str span(cases:2:1) {{\nblock0:\n    v1 = promise_state v0\n    \
             v2 = iconst.i32 1\n    v3 = icmp.eq v1, v2\n    branch v3, block1, block2\nblock1:\n    \
             v4 = promise_value v0\n    return v4\nblock2:\n    v5 = promise_reason v0\n    jump block3(v5)\n{}",
            caught(3, "message", 3)
        ),
        _ => format!("{head}{}", caught(1, "message", 3)),
    };
    parse(&text).unwrap_or_else(|error| panic!("{error:?}\n{text}"))
}
