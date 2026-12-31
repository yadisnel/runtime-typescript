//! A server that writes to a variable of a module which nothing reads, in each request: what it writes is in the arena of
//! the request, so the code must not leave its address in the variable, which the collector goes over once the arena ends.

use rt_gc::{Arena, CollectKind, GcParams, Heap};
use rtc_analysis::analyze;
use rtc_analysis::parallel::Here;
use rtc_codegen_common::backend::{Backend as _, BuildMode, CodegenOptions, Target};
use rtc_codegen_cranelift::Cranelift;
use rtc_codegen_harness::Program;
use rtc_ir::printer::print;
use rtc_lower::{Options, async_sm, lower, preempt, stack_check};
use rtc_types::{File, check};

const HEAP: usize = 64 << 20;
const REQUESTS: usize = 200;
const HOST: Target = if cfg!(target_arch = "x86_64") { Target::X64 } else { Target::Arm64 };

const PROGRAM: &str = r#"
interface Page { readonly path: string; readonly lines: string[] }

let asked = 0;
let length = 0;
let last: Page | null = null;
let first: Page = lasting(0);
let each: string | null = null;
let kept: Page | null = null;

function page(id: number): Page {
  const lines: string[] = [];
  for (let line = 0; line < 20; line += 1) {
    lines.push(`line ${line} of ${id}`);
  }
  return { path: `/pages/${id}`, lines };
}

/** The same for what outlives its request, so that the pages of the others need not. */
function lasting(id: number): Page {
  return { path: `/pages/${id}`, lines: [`first of ${id}`, `last of ${id}`] };
}

export function request(): void {
  asked += 1;
  const made = page(asked);
  last = made;
  for (each of made.lines) {
    length += 0;
  }
  length += made.lines.length + (first = page(asked)).lines.length;
}

export function keep(): void {
  kept = lasting(asked);
}

export function told(): string {
  return `${asked} ${length} ${kept?.path ?? "none"} ${kept?.lines[1] ?? "none"}`;
}
"#;

const HANDLERS: [&str; 3] = ["request", "keep", "told"];

fn compiled(debugger: bool) -> rtc_ir::Program {
    let files = [File { name: "main.ts", text: PROGRAM }];
    let checked = check(&files).link();
    assert_eq!(checked.diagnostics, []);
    let handlers = HANDLERS.map(|name| (0, name.to_owned())).to_vec();
    let analysis =
        analyze(&checked.program, &rtc_analysis::Options { handlers, debugger, ..Default::default() }, &Here);
    let lowered = lower(analysis, &files, Options { release: false, ..Options::default() });
    assert!(lowered.unsupported.is_empty(), "{:?}", lowered.unsupported);
    lowered.program
}

/// How many times the code of `text` stores in the variable `name` of the module.
fn stores(text: &str, name: &str) -> usize {
    let mark = format!(" @main.ts#{name}:");
    let line = text.lines().find(|line| line.starts_with("global ") && line.contains(&mark)).expect("the variable");
    let number = line.split(' ').nth(1).expect("its number");
    text.matches(&format!("store_global {number}, ")).count()
}

/// What the program answers after its requests, with a collection after each one.
fn answer(mut program: rtc_ir::Program) -> String {
    async_sm::split(&mut program);
    preempt::add(&mut program);
    stack_check::add(&mut program);
    let objects = Cranelift.compile_program(&program, &CodegenOptions::new(HOST, BuildMode::Development));
    let objects = objects.expect("it compiles");
    let files: Vec<&[u8]> = objects.iter().map(|object| &*object.bytes).collect();
    let loaded = Program::load_with(&files, HEAP, GcParams { verify: true, ..GcParams::default() });
    loaded.effect("rt_program_init");
    for _ in 0..REQUESTS {
        for handler in ["main.ts::request", "main.ts::keep"] {
            let arena = loaded.run(Arena::enter);
            loaded.effect(handler);
            loaded.run(|| {
                drop(arena);
                Heap::collect(CollectKind::Minor);
                Heap::collect(CollectKind::Major);
            });
        }
    }
    loaded.call("main.ts::told")
}

#[test]
fn a_variable_that_nothing_reads_holds_nothing_of_a_request_that_ended() {
    let program = compiled(false);
    let text: String = program.modules.iter().map(print).collect();
    assert!(text.contains("alloc_arena"), "a request has objects in its arena");
    assert_eq!(["last", "first", "each"].map(|name| stores(&text, name)), [0, 0, 0]);
    assert!(stores(&text, "kept") > 0);
    let expected = format!("{REQUESTS} {} /pages/{REQUESTS} last of {REQUESTS}", REQUESTS * 40);
    assert_eq!(answer(program), expected);
}

#[test]
fn a_debugger_sees_what_a_variable_that_nothing_reads_has() {
    let program = compiled(true);
    let text: String = program.modules.iter().map(print).collect();
    assert!(["last", "first", "each"].iter().all(|name| stores(&text, name) > 0));
}
