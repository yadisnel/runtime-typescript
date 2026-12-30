//! What the cores of a program share and what they do not (003 FR-016).

#![cfg(target_os = "linux")]

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::thread;

use rt_e2e::client::Client;
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;

const CLIENTS: usize = 8;
/// The connections of each client.
const CONNECTIONS: usize = 32;
const REQUESTS: usize = 5;
const TABLE: &[u8] = b"the-table-that-every-core-reads";

/// The numbers that a client is told, whose connections stay on their cores.
fn numbers(server: &Server) -> Vec<usize> {
    let mut told = Vec::new();
    for _ in 0..CONNECTIONS {
        let mut client = Client::connect(server.address);
        let mut last = 0;
        for _ in 0..REQUESTS {
            let body = client.get("/").body;
            let number = body.strip_prefix(r#"{"requests":"#).and_then(|rest| rest.split(',').next());
            let number = number.and_then(|number| number.parse().ok()).unwrap_or_else(|| panic!("{body}"));
            assert!(number > last, "a connection stays on its core: {number} after {last}");
            last = number;
            told.push(number);
        }
    }
    told
}

// covers 003/FR-016
#[test]
fn each_core_has_the_state_of_the_modules_and_all_of_them_the_same_table() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let program = Toolchain::install(folder).program_with("cores", &folder.join("cores"), &["--strip"]);
    let bytes = fs::read(&program).expect("the executable");
    assert_eq!(bytes.windows(TABLE.len()).filter(|part| *part == TABLE).count(), 1, "the table is there once");

    let server = Server::start(&program, &[("RT_CORES", "4")]);
    // The kernel gives a connection to the core of the CPU where it arrives (002 FR-011), so the clients run at once.
    let answers = thread::scope(|scope| {
        let clients: Vec<_> = (0..CLIENTS).map(|_| scope.spawn(|| numbers(&server))).collect();
        clients.into_iter().flat_map(|client| client.join().expect("a client")).collect::<Vec<_>>()
    });
    // How many answers said each number.
    let mut said: BTreeMap<usize, usize> = BTreeMap::new();
    for number in answers {
        *said.entry(number).or_default() += 1;
    }
    // Each core counts from 1 without a gap, so as many cores say a number as said the one after it, or more.
    let cores = said[&1];
    assert!((2..=4).contains(&cores), "{cores} cores answered: {said:?}");
    assert!(said.values().is_sorted_by(|one, next| one >= next), "{said:?}");
    assert!((1..).zip(said.keys()).all(|(expected, number)| expected == *number), "{said:?}");
    assert_eq!(server.stop().code, Some(0));
}
