//! The processes of `rt dev` (041 FR-004, FR-005). The program that they run is this test (`harness = false`): with the
//! variables of `rt dev` it does what its arguments say, and without them it runs the cases.

use std::os::unix::net::UnixDatagram;
use std::path::{Path, PathBuf};
use std::process::exit;
use std::time::{Duration, Instant};

use rt_cli::dev::folder::Folder;
use rt_cli::dev::process::{Options, Processes, Start};
use rt_std_http::dev::{BUILD_VARIABLE, HANDOVER_VARIABLE, HOST_VARIABLE, SOCKET_VARIABLE};

const LONG: Duration = Duration::from_secs(20);
/// The socket where the program says what it was given, next to the folder of `rt dev`.
const REPORT: &str = "report";

fn variable(name: &str) -> String {
    std::env::var(name).unwrap_or_default()
}

/// The program: it tells what it was given and does what its last argument says.
fn program() -> ! {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let socket = UnixDatagram::unbound().expect("a socket");
    let given = [HOST_VARIABLE, "PORT", "RT_CORES", BUILD_VARIABLE, HANDOVER_VARIABLE].map(variable).join(",");
    let report = format!("{given} {}", arguments.join(" "));
    let hub = PathBuf::from(variable(SOCKET_VARIABLE));
    let place = hub.ancestors().nth(2).expect("the folder of the case");
    socket.send_to(report.as_bytes(), place.join(REPORT)).expect("said");
    let build = variable(BUILD_VARIABLE);
    match arguments.last().map(String::as_str) {
        Some("fails") => exit(3),
        Some("waits") => std::thread::sleep(LONG),
        // The second build is not ready.
        Some("fails-later") if build == "2" => exit(4),
        _ => {}
    }
    socket.send_to(b"STATUS=x", variable("NOTIFY_SOCKET")).expect("said");
    socket.send_to(b"STATUS=y\nREADY=1\n", variable("NOTIFY_SOCKET")).expect("said");
    if arguments.last().is_some_and(|last| last == "ends") {
        exit(5);
    }
    std::thread::sleep(LONG);
    exit(6)
}

struct Case {
    place: PathBuf,
    reports: UnixDatagram,
    processes: Processes,
    /// Whether the next process has the pages of the one before.
    keeps_pages: bool,
}

impl Case {
    fn new(options: Options) -> Self {
        let place = std::env::temp_dir().join(format!("rtp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&place);
        std::fs::create_dir_all(&place).expect("a folder");
        let reports = UnixDatagram::bind(place.join(REPORT)).expect("a socket");
        reports.set_read_timeout(Some(LONG)).expect("a time");
        let processes = Processes::new(Folder::new(&place).expect("a folder"), options);
        Self { place, reports, processes, keeps_pages: false }
    }

    fn start(&mut self) -> Start {
        let program = std::env::current_exe().expect("this program");
        let started = Instant::now();
        let start = self.processes.start((&program, self.keeps_pages), || started.elapsed() > LONG);
        start.expect("it starts")
    }

    fn report(&self) -> String {
        let mut buffer = [0; 1024];
        let length = self.reports.recv(&mut buffer).expect("a report");
        String::from_utf8_lossy(&buffer[..length]).into_owned()
    }

    fn ended(&mut self) -> Option<i32> {
        let start = Instant::now();
        while start.elapsed() < LONG {
            if let Some(status) = self.processes.ended() {
                return status.code();
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("it goes on");
    }
}

impl Drop for Case {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.place);
    }
}

fn arguments(last: &str) -> Vec<String> {
    vec!["a b".to_owned(), last.to_owned()]
}

fn the_next_process_takes_the_place_of_the_one_that_serves() {
    let options = Options { arguments: arguments("serves"), ..Options::default() };
    let mut case = Case::new(options);
    assert!(!case.processes.is_serving());
    assert!(matches!(case.start(), Start::Serves(1)));
    assert!(case.report().ends_with("/handover a b serves"));
    assert_eq!((case.processes.is_serving(), case.processes.leaving()), (true, 0));
    assert!(matches!(case.start(), Start::Serves(2)));
    // The one before has its time to finish.
    assert!(case.processes.ended().is_none());
    assert_eq!((case.processes.is_serving(), case.processes.leaving()), (true, 1));
}

fn a_process_with_the_same_pages_has_the_number_of_their_build() {
    let mut case = Case::new(Options { arguments: arguments("serves"), ..Options::default() });
    let mut started = |keeps_pages, number| {
        case.keeps_pages = keeps_pages;
        assert!(matches!(case.start(), Start::Serves(found) if found == number));
        let report = case.report();
        assert!(report.starts_with(&format!(",,,{number},")), "{report}");
    };
    started(false, 1);
    started(true, 1);
    started(true, 1);
    // No page has had the number.
    started(false, 4);
    started(true, 4);
}

fn the_program_has_what_the_command_line_says() {
    let options = Options {
        port: Some(81),
        host: Some("::".to_owned()),
        cores: Some(2),
        arguments: arguments("serves"),
        ..Options::default()
    };
    let mut case = Case::new(options);
    assert!(matches!(case.start(), Start::Serves(1)));
    let report = case.report();
    assert!(report.starts_with("::,81,2,1,/") && report.ends_with("/handover a b serves"), "{report}");
}

fn a_process_that_ends_before_it_is_ready_changes_nothing() {
    let mut case = Case::new(Options { arguments: arguments("fails-later"), ..Options::default() });
    assert!(matches!(case.start(), Start::Serves(1)));
    assert!(matches!(case.start(), Start::Ended(status) if status.code() == Some(4)));
    assert_eq!((case.processes.is_serving(), case.processes.leaving()), (true, 0));
    let mut case = Case::new(Options { arguments: arguments("fails"), ..Options::default() });
    assert!(matches!(case.start(), Start::Ended(status) if status.code() == Some(3)));
    assert!(!case.processes.is_serving());
}

fn a_newer_change_ends_the_wait() {
    let mut case = Case::new(Options { arguments: arguments("waits"), ..Options::default() });
    let program = std::env::current_exe().expect("this program");
    let mut asked = 0;
    let start = case.processes.start((&program, false), || {
        asked += 1;
        asked == 3
    });
    assert!(matches!(start, Ok(Start::Stale)), "{start:?}");
    assert!(!case.processes.is_serving());
}

fn what_a_process_said_before_it_ended_is_read() {
    let mut case = Case::new(Options { arguments: arguments("ends"), ..Options::default() });
    let program = std::env::current_exe().expect("this program");
    // The process says that it is ready and ends while nobody reads.
    let start = case.processes.start((&program, false), || {
        std::thread::sleep(Duration::from_millis(500));
        false
    });
    assert!(matches!(start, Ok(Start::Serves(1))), "{start:?}");
}

fn a_process_that_ends_on_its_own_is_told_once() {
    let mut case = Case::new(Options { arguments: arguments("ends"), ..Options::default() });
    assert!(matches!(case.start(), Start::Serves(1)));
    assert_eq!(case.ended(), Some(5));
    assert!(!case.processes.is_serving() && case.processes.ended().is_none());
}

fn a_program_that_is_not_there_is_an_error() {
    let mut case = Case::new(Options::default());
    assert!(case.processes.start((Path::new("/nowhere/app"), false), || false).is_err());
    let mut case = Case::new(Options { is_inspected: true, ..Options::default() });
    let start = case.processes.start((Path::new("/nowhere/app"), false), || false);
    // Without `gdbserver` there is nothing to run, and with it there is no program.
    assert!(matches!(start, Err(_) | Ok(Start::Ended(_))), "{start:?}");
}

fn main() {
    if std::env::var_os(SOCKET_VARIABLE).is_some() {
        program();
    }
    let cases: [(&str, fn()); 8] = [
        (
            "the_next_process_takes_the_place_of_the_one_that_serves",
            the_next_process_takes_the_place_of_the_one_that_serves,
        ),
        (
            "a_process_with_the_same_pages_has_the_number_of_their_build",
            a_process_with_the_same_pages_has_the_number_of_their_build,
        ),
        ("the_program_has_what_the_command_line_says", the_program_has_what_the_command_line_says),
        (
            "a_process_that_ends_before_it_is_ready_changes_nothing",
            a_process_that_ends_before_it_is_ready_changes_nothing,
        ),
        ("a_newer_change_ends_the_wait", a_newer_change_ends_the_wait),
        ("what_a_process_said_before_it_ended_is_read", what_a_process_said_before_it_ended_is_read),
        ("a_process_that_ends_on_its_own_is_told_once", a_process_that_ends_on_its_own_is_told_once),
        ("a_program_that_is_not_there_is_an_error", a_program_that_is_not_there_is_an_error),
    ];
    for (name, case) in cases {
        case();
        println!("{name}: ok");
    }
}
