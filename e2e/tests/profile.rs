//! The profile of the cores of a server that works.

#![cfg(target_os = "linux")]

#[path = "../../crates/rt-std-telemetry/tests/support/pprof.rs"]
mod read;

use std::cmp::Reverse;
use std::collections::HashMap;
use std::fs;
use std::io::{Read as _, Write as _};
use std::net::{SocketAddr, TcpStream};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use read::{Profile, Sample};
use rt_deflate::gzip::decompress;
use rt_e2e::client::Client;
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;

const CORES: u64 = 2;
const SECONDS: u64 = 3;
const NANOS: u64 = 1_000_000_000;
/// How many samples the server takes of a core in each second of its CPU.
const HERTZ: u64 = 99;
/// The name of what is not of the program.
const NATIVE: &str = "<native>";

/// The status and the body of a `GET` of `path`.
fn get(address: SocketAddr, path: &str) -> (String, Vec<u8>) {
    let mut stream = TcpStream::connect(address).expect("a connection");
    write!(stream, "GET {path} HTTP/1.1\r\nhost: a\r\nconnection: close\r\n\r\n").expect("a request");
    let mut answer = Vec::new();
    stream.read_to_end(&mut answer).expect("an answer");
    let end = answer.windows(4).position(|part| part == b"\r\n\r\n").expect("a head");
    let head = String::from_utf8(answer[..end].to_vec()).expect("a text");
    (head.lines().next().expect("a status").to_owned(), answer[end + 4..].to_vec())
}

fn has(bytes: &[u8], text: &str) -> bool {
    bytes.windows(text.len()).any(|part| part == text.as_bytes())
}

/// How many counters of the kernel the server has open: a profile takes its samples from one for each core.
fn samplers(server: &Server) -> usize {
    let files = fs::read_dir(format!("/proc/{}/fd", server.id())).expect("the files of the server");
    let targets = files.filter_map(|file| fs::read_link(file.ok()?.path()).ok());
    targets.filter(|target| target.as_os_str() == "anon_inode:[perf_event]").count()
}

#[test]
fn a_profile_names_the_function_that_takes_the_cpu() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let settings = "\n[observability]\nprofiling = true\n";
    let program = Toolchain::install(folder).program_set("metrics", &folder.join("profile"), settings);
    let server = Server::start(&program, &[("RT_CORES", &CORES.to_string())]);
    let address = server.address;
    let before = samplers(&server);
    let is_done = AtomicBool::new(false);
    let (first, second, during) = thread::scope(|scope| {
        scope.spawn(|| {
            let mut client = Client::connect(address);
            while !is_done.load(Ordering::Relaxed) {
                assert_eq!(client.get("/busy/2000000").status, 200);
            }
        });
        let first = scope.spawn(move || get(address, &format!("/_rt/debug/profile?seconds={SECONDS}")));
        thread::sleep(std::time::Duration::from_secs(1));
        let second = get(address, "/_rt/debug/profile?seconds=1");
        let during = samplers(&server);
        let first = first.join().expect("a profile");
        is_done.store(true, Ordering::Relaxed);
        (first, second, during)
    });
    // The kernel samples each core during the profile, and neither before nor after it.
    let cores = usize::try_from(CORES).expect("a few cores");
    assert_eq!([during, samplers(&server)], [before + cores, before]);
    assert_eq!(first.0, "HTTP/1.1 200 OK", "{}", String::from_utf8_lossy(&first.1));
    assert!(second.0.starts_with("HTTP/1.1 409 "), "{}", second.0);
    let heap = get(address, "/_rt/debug/heap");
    assert_eq!(heap.0, "HTTP/1.1 200 OK");
    for text in ["{\"cores\":[{\"core\":0,", "{\"core\":1,", "\"name\":\"string\"", "\"retained\":"] {
        assert!(has(&heap.1, text), "no {text} in {}", String::from_utf8_lossy(&heap.1));
    }
    let texts = decompress(&first.1).expect("gzip");
    assert!(has(&texts, "src/routes/busy/[rounds].ts"), "the profile does not say the file");
    let profile = Profile::read(&first.1);
    assert_eq!(profile.kinds(1), [["samples", "count"], ["cpu", "nanoseconds"]]);
    assert_eq!([10, 12].map(|field| profile.number(field)), [SECONDS * NANOS, NANOS / HERTZ]);
    let samples = profile.samples();
    assert!(samples.iter().all(|sample| sample.core < CORES), "{samples:?}");
    let by_function = cpu_of_each(&samples);
    let all: u64 = by_function.iter().map(|(_, nanos)| nanos).sum();
    let (name, most) = &by_function[0];
    assert_eq!(name, "mixedDigits", "{by_function:?}");
    // The core that the client keeps busy does nothing else, and it works most of the time.
    assert!(most * 2 > all && all * 2 > SECONDS * NANOS, "{by_function:?}");
}

/// The CPU that each function took by itself, from the one that took the most on. What is not of the program counts for
/// the function that called it.
fn cpu_of_each(samples: &[Sample]) -> Vec<(String, u64)> {
    let mut all: HashMap<String, u64> = HashMap::new();
    for sample in samples {
        let own = sample.stack.iter().find(|(name, _)| name != NATIVE);
        let name = own.map_or(NATIVE, |(name, _)| name);
        *all.entry(name.to_owned()).or_default() += sample.numbers[1];
    }
    let mut all: Vec<_> = all.into_iter().collect();
    all.sort_by_key(|(_, nanos)| Reverse(*nanos));
    all
}
