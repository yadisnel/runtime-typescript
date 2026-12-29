//! The memory of the requests that wait (009 SC-002): 50,000 calls of a compiled `async` handler, each in an arena of
//! its own as in the server, wait for a promise that something else settles. The count is of the whole process, so it
//! has the arenas, the heap and the lists of the runtime. The handler reads who asks, looks for rows and writes a text
//! with them.

use rt_gc::{Arena, CollectKind, GcParams, Heap};
use rtc_analysis::analyze;
use rtc_analysis::parallel::Here;
use rtc_codegen_common::backend::{Backend as _, BuildMode, CodegenOptions, Target};
use rtc_codegen_common::layout::ShapeLayout;
use rtc_codegen_cranelift::Cranelift;
use rtc_codegen_harness::Program;
use rtc_codegen_harness::counting::{Counting, in_use};
use rtc_lower::{Options, async_sm, inline, lower, preempt, stack_check};
use rtc_types::{File, check};

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// The memory of the core, which the requests fill in part.
const HEAP: usize = 1 << 30;
const REQUESTS: usize = 50_000;
/// The most that a request that waits can take, and the state of a function that waits.
const REQUEST_LIMIT: usize = 2 << 10;
const STATE_LIMIT: u32 = 512;

const HOST: Target = if cfg!(target_arch = "x86_64") { Target::X64 } else { Target::Arm64 };

const PROGRAM: &str = r#"
interface User { readonly id: number; readonly name: string; readonly roles: string[] }
interface Row { readonly id: number; readonly title: string; readonly done: boolean }

const waiting: (() => void)[] = [];
let asked = 0;
let answers = 0;
let length = 0;

function settled(): Promise<void> {
  return new Promise((resolve) => { waiting.push(resolve); });
}

async function userOf(headers: Map<string, string>): Promise<User> {
  const session = headers.get("cookie") ?? "";
  await settled();
  return { id: session.length, name: `user ${session}`, roles: ["reader", "writer"] };
}

async function rowsOf(user: User, page: number): Promise<Row[]> {
  await settled();
  return [0, 1, 2].map((at) => ({ id: page * 10 + at, title: `${user.name} ${at}`, done: at === 1 }));
}

async function handle(id: number): Promise<string> {
  const headers = new Map([["host", "example.test"], ["accept", "text/html"], ["cookie", `s${id}`]]);
  const url = `/tasks?page=${id}`;
  const page = Number(url.slice(url.indexOf("=") + 1));
  const user = await userOf(headers);
  const rows = await rowsOf(user, page);
  const items = rows.filter((row) => !row.done).map((row) => `<li>${row.title}</li>`);
  return `<h1>${user.name}</h1><ul>${items.join("")}</ul>`;
}

export async function request(): Promise<void> {
  asked += 1;
  const text = await handle(asked);
  answers += 1;
  length += text.length;
}

export function settle(): void {
  for (const resolve of waiting.splice(0)) {
    resolve();
  }
}

export function told(): string {
  return `${asked} ${answers} ${length} ${waiting.length}`;
}
"#;

const HANDLERS: [&str; 3] = ["request", "settle", "told"];

fn compiled() -> rtc_ir::Program {
    let files = [File { name: "main.ts", text: PROGRAM }];
    let checked = check(&files).link();
    assert_eq!(checked.diagnostics, []);
    let handlers = HANDLERS.map(|name| (0, name.to_owned())).to_vec();
    let analysis = analyze(&checked.program, &rtc_analysis::Options { handlers, ..Default::default() }, &Here);
    let lowered = lower(analysis, &files, Options { release: false, ..Options::default() });
    assert!(lowered.unsupported.is_empty(), "{:?}", lowered.unsupported);
    let mut program = lowered.program;
    inline::run(&mut program, &lowered.inlined);
    async_sm::split(&mut program);
    preempt::add(&mut program);
    stack_check::add(&mut program);
    program
}

/// The bytes of the state of each function of the program that waits, with its name.
fn states(program: &rtc_ir::Program) -> Vec<(String, u32)> {
    let mut states = Vec::new();
    for module in &program.modules {
        for (at, shape) in module.shapes.iter().enumerate().filter(|(_, shape)| shape.name.ends_with(".@state")) {
            let at = u32::try_from(at).expect("few shapes");
            states.push((shape.name.clone(), ShapeLayout::of(module, at).size));
        }
    }
    states
}

/// What the program tells of itself after `requests` calls. The text of each one has the digits of its number three
/// times.
fn answer(requests: usize) -> String {
    let length: usize = (1..=requests).map(|id| 58 + 3 * id.to_string().len()).sum();
    format!("{requests} {requests} {length} 0")
}

#[test]
fn a_request_that_waits_costs_under_two_kib() {
    let program = compiled();
    let states = states(&program);
    assert!(states.len() >= 4, "{states:?}");
    assert!(states.iter().all(|(_, size)| *size < STATE_LIMIT), "{states:?}");
    let objects = Cranelift.compile_program(&program, &CodegenOptions::new(HOST, BuildMode::Development));
    let objects = objects.expect("it compiles");
    let files: Vec<&[u8]> = objects.iter().map(|object| &*object.bytes).collect();
    let loaded = Program::load_with(&files, HEAP, GcParams::default());
    // The modules start outside any arena.
    loaded.effect("rt_program_init");
    let mut arenas = Vec::with_capacity(REQUESTS);
    loaded.run(|| {
        let before = in_use();
        for _ in 0..REQUESTS {
            arenas.push(Arena::enter());
            loaded.begin("main.ts::request");
            rt_abi::microtasks::run();
        }
        let with_garbage = (in_use() - before) / REQUESTS;
        // The runtime collects while the core has nothing to do, as when its requests wait.
        Heap::collect(CollectKind::Major);
        let each = (in_use() - before) / REQUESTS;
        println!("bytes for each request that waits: {with_garbage}, and {each} once collected; states: {states:?}");
        // Each wait of a request ends, and every one answers with what it had.
        for _ in 0..2 {
            loaded.effect("main.ts::settle");
            rt_abi::microtasks::run();
        }
        // The last one started is the current one.
        while arenas.pop().is_some() {}
        assert!(each < REQUEST_LIMIT, "{each} bytes for each request");
    });
    assert_eq!(loaded.call("main.ts::told"), answer(REQUESTS));
}
