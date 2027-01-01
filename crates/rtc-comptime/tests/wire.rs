//! What the build and the program that evaluates its calls of `comptime` say to each other.

use std::time::Duration;

use rt_abi::fail::{EXIT_ABORT, EXIT_OUT_OF_MEMORY};
use rtc_codegen_common::backend::CodegenError;
use rtc_comptime::wire::{Request, answer_of, framed};
use rtc_comptime::worker::{Evaluation, Failure, Reason, Results, reason_of_end};
use rtc_comptime::world::{Denied, Read, World};
use rtc_ir::parser::parse;
use rtc_ir::{Initializers, Module, Program};

const TEXT: &str = "module \"main.ts\"\nfile \"main.ts\"\n\nfn @main.ts#@comptime() -> i32 span(main.ts:1:1) {\n\
    block0:\n    v0 = iconst.i32 1\n    return v0\n}\n";

fn module() -> Module {
    parse(TEXT).expect("a module")
}

fn request(initializers: Initializers) -> Request {
    let evaluation = |function: &str, is_copied| Evaluation {
        function: function.to_owned(),
        is_copied,
        start: is_copied.then(|| "start".to_owned()),
    };
    Request {
        program: Program { modules: vec![module(), Module::default()], initializers, ..Program::default() },
        evaluations: vec![evaluation("main.ts#@comptime", true), evaluation("é", false)],
        heap: 1 << 33,
        world: World { root: "/project".into(), patterns: vec!["content/**".to_owned()], time: Some(-1000) },
        locales: vec![0, 255],
    }
}

#[test]
fn a_request_is_read_as_it_was_written() {
    let each = Initializers::Each(vec!["main.ts#@prepare".to_owned()]);
    for initializers in [each, Initializers::Each(Vec::new()), Initializers::Waiting("rt:all".to_owned())] {
        let request = request(initializers);
        assert_eq!(Request::decode(&request.encode()), Some(request));
    }
}

#[test]
fn a_request_cut_anywhere_is_none() {
    let bytes = request(Initializers::Waiting("rt:all".to_owned())).encode();
    for end in 0..bytes.len() {
        assert_eq!(Request::decode(&bytes[..end]), None, "{end}");
    }
    let more: Vec<u8> = bytes.iter().copied().chain([0]).collect();
    assert_eq!(Request::decode(&more), None);
}

fn results() -> Results {
    let read = |path: &str, is_folder, hash| Read { path: path.to_owned(), is_folder, hash };
    Results {
        modules: vec![module()],
        reads: vec![read("content/é.md", false, Some([7; 32])), read("content", true, None)],
    }
}

#[test]
fn results_cut_anywhere_are_none() {
    let bytes = results().encode();
    assert_eq!(Results::decode(&bytes), Some(results()));
    for end in 0..bytes.len() {
        assert_eq!(Results::decode(&bytes[..end]), None, "{end}");
    }
}

#[test]
fn an_answer_is_read_as_it_was_written() {
    let reasons = [
        Reason::Threw("Error: no\n    at f (main.ts:1:2)".to_owned()),
        Reason::Codegen(CodegenError::new("main.ts", "too large")),
        Reason::Unfit("a value of type decimal".to_owned()),
        Reason::Memory,
        Reason::Unconfined("no Landlock".to_owned()),
        Reason::TimedOut(Duration::from_millis(1500)),
        Reason::Broken("signal 9".to_owned()),
        Reason::Denied(Denied::Read("../a".to_owned())),
        Reason::Denied(Denied::Write),
        Reason::Denied(Denied::Network),
        Reason::Denied(Denied::Process),
        Reason::Denied(Denied::Clock),
        Reason::Denied(Denied::Varying("random bytes".to_owned())),
    ];
    let failures = reasons.into_iter().flat_map(|reason| {
        [Some("main.ts#@comptime".to_owned()), None].map(|function| Err(Failure { function, reason: reason.clone() }))
    });
    for answer in failures.chain([Ok(results()), Ok(Results::default())]) {
        let out = framed(&answer);
        assert_eq!(answer_of(&out), Some(answer));
        // Nothing goes before it nor after it.
        assert_eq!(answer_of(&[b"loading\n", &*out].concat()), None);
        assert_eq!(answer_of(&[&*out, b"\n"].concat()), None);
    }
}

#[test]
fn the_runtime_ends_the_process_without_memory_or_with_a_defect() {
    assert_eq!(reason_of_end("rt: core 0", EXIT_OUT_OF_MEMORY), Reason::Memory);
    assert_eq!(reason_of_end("rt: defect", EXIT_ABORT), Reason::Broken("rt: defect".to_owned()));
}

#[test]
fn what_is_no_answer_is_none() {
    let whole = framed(&Ok(results()));
    for bytes in [&[][..], b"1234567", b"12345678", &whole[..whole.len() - 1], &[255; 8], &[0; 8]] {
        assert_eq!(answer_of(bytes), None, "{bytes:?}");
    }
}
