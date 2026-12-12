//! Parallel loading (006 FR-015, T016): a pool of threads with the parser's stack builds the same graph as the
//! caller's thread alone.

use std::fmt::Write as _;
use std::sync::Mutex;

use rtc_resolve::entries::entries;
use rtc_resolve::graph::{Graph, Job, Loaded, Pool, build, build_with};
use rtc_resolve::provider::MemoryProvider;
use rtc_resolve::rules::Context;
use rtc_syntax::parse::PARSER_STACK;

/// A pool of `threads` threads that take jobs in turn, as a driver would run them on the host's cores.
struct Threads(usize);

impl<'a> Pool<'a> for Threads {
    fn run(&self, jobs: Vec<Job<'a>>) -> Vec<Loaded> {
        let count = jobs.len();
        let pending = Mutex::new(jobs.into_iter().enumerate().collect::<Vec<_>>());
        let done: Mutex<Vec<Option<Loaded>>> = Mutex::new((0..count).map(|_| None).collect());
        std::thread::scope(|scope| {
            for _ in 0..self.0 {
                std::thread::Builder::new()
                    .stack_size(PARSER_STACK)
                    .spawn_scoped(scope, || {
                        loop {
                            let Some((i, job)) = pending.lock().expect("the queue").pop() else { break };
                            let loaded = job();
                            done.lock().expect("the results")[i] = Some(loaded);
                        }
                    })
                    .expect("a thread");
            }
        });
        done.into_inner().expect("the results").into_iter().map(|l| l.expect("every job ran")).collect()
    }
}

/// A project of 60 modules: a chain, fans, a cycle, a JSON module and errors.
fn project() -> MemoryProvider {
    let mut p = MemoryProvider::default();
    let mut main = String::new();
    for i in 0..20 {
        let _ = writeln!(main, "import {{ v{i} }} from \"./m{i}\";");
        let next = if i + 1 < 20 { format!("import \"./m{}\";\n", i + 1) } else { "import \"./m0\";\n".to_owned() };
        let body = format!("{next}import {{ w }} from \"./leaf{}\";\nexport const v{i}: number = w + {i};\n", i % 7);
        p.insert_file(&format!("/p/src/m{i}.ts"), body.into_bytes());
    }
    for i in 0..7 {
        let text = if i == 3 { "export const w = ;\n".to_owned() } else { format!("export const w = {i};\n") };
        p.insert_file(&format!("/p/src/leaf{i}.ts"), text.into_bytes());
    }
    main.push_str("import data from \"./d.json\" with { type: \"json\" };\nimport \"./missing\";\n");
    p.insert_file("/p/src/main.ts", main.into_bytes());
    p.insert_file("/p/src/d.json", b"[1, 2]".to_vec());
    for i in 0..30 {
        p.insert_file(
            &format!("/p/src/routes/r{i}.tsx"),
            format!(
                "import {{ v{} }} from \"../m{}\";\nexport default () => <p>{{v{}}}</p>;\n",
                i % 20,
                i % 20,
                i % 20
            )
            .into_bytes(),
        );
    }
    p
}

/// What must be equal between two builds, as text.
fn summary(g: &Graph) -> String {
    let modules: Vec<&str> = g.modules.iter().map(|m| m.path.as_str()).collect();
    let diagnostics: Vec<String> =
        g.diagnostics.iter().map(|d| format!("{} {} {}", d.code, d.module, d.start)).collect();
    let targets: Vec<Vec<Option<usize>>> =
        g.modules.iter().map(|m| m.imports.iter().map(|e| e.target).collect()).collect();
    format!("{modules:?}\n{:?}\n{:?}\n{diagnostics:?}\n{targets:?}", g.order, g.cycles)
}

#[test]
fn a_pool_of_threads_builds_the_same_graph() {
    let provider = project();
    let context = Context { project: "/p".to_owned(), toolchain: "/t".to_owned(), ..Context::default() };
    let found = entries(&provider, "/p");
    let serial = std::thread::scope(|scope| {
        std::thread::Builder::new()
            .stack_size(PARSER_STACK)
            .spawn_scoped(scope, || build(&provider, &context, &found))
            .expect("a thread")
            .join()
            .expect("no panic")
    });
    assert!(serial.modules.len() > 55, "{}", serial.modules.len());
    assert!(!serial.diagnostics.is_empty() && !serial.cycles.is_empty());
    for threads in [1, 2, 8] {
        let parallel = build_with(&provider, &context, &found, &Threads(threads));
        assert_eq!(summary(&parallel), summary(&serial), "{threads} threads");
    }
}
