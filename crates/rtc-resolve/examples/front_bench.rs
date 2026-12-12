//! The front of the compiler measured (006 T018): parsing speed on one core over SWC's TypeScript fixtures (SC-002) and
//! the build of the module graph of `examples/modules-200` with a pool of threads (SC-003). Each measure runs once to
//! warm up, then `--rounds` times; the output is one JSON object with every round, which
//! `bench/scenarios/compiler-front/run.sh` turns into medians and spreads.
//!
//! `cargo run --release -p rtc-resolve --example front_bench -- [--rounds N] [--threads N]`

use std::path::{Path, PathBuf};
use std::sync::{Mutex, mpsc};
use std::time::Instant;

use rtc_resolve::entries::entries;
use rtc_resolve::graph::{Job, Loaded, Pool, build_with};
use rtc_resolve::provider::MemoryProvider;
use rtc_resolve::rules::Context;
use rtc_syntax::ext::{ModuleKind, classify};
use rtc_syntax::parse::{PARSER_STACK, parse_file};

/// A pool of threads with the parser's stack that live for the whole build, as the driver keeps one per host core:
/// jobs go to them through a channel and come back with their index.
struct Threads<'a> {
    jobs: Mutex<mpsc::Sender<(usize, Job<'a>)>>,
    done: Mutex<mpsc::Receiver<(usize, Loaded)>>,
}

impl<'a> Threads<'a> {
    fn start<'scope>(scope: &'scope std::thread::Scope<'scope, '_>, count: usize) -> Self
    where
        'a: 'scope,
    {
        let (send_job, take_job) = mpsc::channel::<(usize, Job<'a>)>();
        let (send_done, take_done) = mpsc::channel();
        let take_job = std::sync::Arc::new(Mutex::new(take_job));
        for _ in 0..count {
            let (take_job, send_done) = (take_job.clone(), send_done.clone());
            std::thread::Builder::new()
                .stack_size(PARSER_STACK)
                .spawn_scoped(scope, move || {
                    loop {
                        let next = take_job.lock().expect("the queue").recv();
                        let Ok((i, job)) = next else { break };
                        if send_done.send((i, job())).is_err() {
                            break;
                        }
                    }
                })
                .expect("a thread");
        }
        Self { jobs: Mutex::new(send_job), done: Mutex::new(take_done) }
    }
}

impl<'a> Pool<'a> for Threads<'a> {
    fn run(&self, jobs: Vec<Job<'a>>) -> Vec<Loaded> {
        let count = jobs.len();
        for (i, job) in jobs.into_iter().enumerate() {
            self.jobs.lock().expect("the sender").send((i, job)).expect("the workers");
        }
        let mut done: Vec<Option<Loaded>> = (0..count).map(|_| None).collect();
        let receiver = self.done.lock().expect("the receiver");
        for _ in 0..count {
            let (i, loaded) = receiver.recv().expect("a result");
            done[i] = Some(loaded);
        }
        done.into_iter().map(|l| l.expect("every job ran")).collect()
    }
}

/// Every file under `dir`, recursively, sorted.
fn walk(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(d) = pending.pop() {
        for entry in std::fs::read_dir(&d).expect("a folder").flatten() {
            let path = entry.path();
            if entry.file_type().expect("a type").is_dir() { pending.push(path) } else { out.push(path) }
        }
    }
    out.sort();
    out
}

/// The value after `flag` in the arguments, or `default`.
fn arg(flag: &str, default: usize) -> usize {
    let args: Vec<String> = std::env::args().collect();
    args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).map_or(default, |v| v.parse().expect("a number"))
}

/// Megabytes per second of parsing the TypeScript fixtures on one thread, per round after a warm-up.
fn parse_rounds(root: &Path, rounds: usize) -> (usize, usize, Vec<f64>) {
    let mut files = Vec::new();
    for folder in ["tsc", "typescript"] {
        for path in walk(&root.join("crates/rtc-swc/tests/fixtures").join(folder)) {
            if let ModuleKind::Source(kind) = classify(&path.to_string_lossy()) {
                files.push((std::fs::read(&path).expect("a fixture"), kind));
            }
        }
    }
    let bytes: usize = files.iter().map(|(b, _)| b.len()).sum();
    let count = files.len();
    let results = std::thread::Builder::new()
        .stack_size(PARSER_STACK)
        .spawn(move || {
            (0..=rounds)
                .map(|_| {
                    let start = Instant::now();
                    for (source, kind) in &files {
                        std::hint::black_box(parse_file(source, *kind));
                    }
                    // The corpus is a few megabytes, far below the 2^52 bytes an f64 holds exactly.
                    f64::from(u32::try_from(bytes).expect("a corpus under 4 GiB")) / 1e6 / start.elapsed().as_secs_f64()
                })
                .skip(1)
                .collect()
        })
        .expect("a thread")
        .join()
        .expect("no panic");
    (count, bytes, results)
}

/// Milliseconds to build the graph of `examples/modules-200` with `threads` threads, per round after a warm-up.
fn graph_rounds(root: &Path, rounds: usize, threads: usize) -> (usize, Vec<f64>) {
    let project = root.join("examples/modules-200");
    let mut provider = MemoryProvider::default();
    for path in walk(&project) {
        let rel = path.strip_prefix(&project).expect("inside").to_string_lossy().replace('\\', "/");
        provider.insert_file(&format!("/p/{rel}"), std::fs::read(&path).expect("a file"));
    }
    let context = Context { project: "/p".to_owned(), toolchain: "/t".to_owned(), ..Context::default() };
    let mut modules = 0;
    let times = std::thread::scope(|scope| {
        let pool = Threads::start(scope, threads);
        (0..=rounds)
            .map(|_| {
                let start = Instant::now();
                let graph = build_with(&provider, &context, &entries(&provider, "/p"), &pool);
                let ms = start.elapsed().as_secs_f64() * 1e3;
                assert!(graph.diagnostics.is_empty(), "{:?}", graph.diagnostics.first());
                modules = graph.modules.len();
                ms
            })
            .skip(1)
            .collect()
    });
    (modules, times)
}

/// The median and the spread (largest minus smallest) of the rounds.
fn median_spread(rounds: &[f64]) -> (f64, f64) {
    let mut sorted = rounds.to_vec();
    sorted.sort_by(f64::total_cmp);
    let mid = sorted.len() / 2;
    let median = if sorted.len() % 2 == 1 { sorted[mid] } else { f64::midpoint(sorted[mid - 1], sorted[mid]) };
    (median, sorted[sorted.len() - 1] - sorted[0])
}

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let rounds = arg("--rounds", 5);
    let threads = arg("--threads", 8);
    let (files, bytes, parse) = parse_rounds(&root, rounds);
    let (modules, graph) = graph_rounds(&root, rounds, threads);
    let (parse_median, parse_spread) = median_spread(&parse);
    let (graph_median, graph_spread) = median_spread(&graph);
    println!(
        "{{\"parse\": {{\"files\": {files}, \"bytes\": {bytes}, \"mb_per_s\": {parse:?}, \"median\": {parse_median:.2}, \"spread\": {parse_spread:.2}}}, \"graph\": {{\"modules\": {modules}, \"threads\": {threads}, \"ms\": {graph:?}, \"median\": {graph_median:.2}, \"spread\": {graph_spread:.2}}}}}"
    );
}
