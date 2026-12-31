//! Who traces a process, from the text that Linux gives of it.

use rt_abi::debugger::has_tracer;
use rt_abi::entry::rt_debugger_attached;

/// The first lines of `/proc/self/status`, with the process that traces it.
fn status(tracer: &str) -> String {
    format!(
        "Name:\tapp\nUmask:\t0022\nState:\tR (running)\nPid:\t41\nPPid:\t7\nTracerPid:\t{tracer}\nUid:\t0\t0\t0\t0\n"
    )
}

#[test]
fn a_process_has_a_tracer_when_its_status_names_one() {
    assert!(has_tracer(&status("7")));
    assert!(!has_tracer(&status("0")));
}

#[test]
fn a_status_that_does_not_say_it_has_none() {
    for text in ["", "Name:\tapp\nPid:\t41\n", &status(""), &status("many")] {
        assert!(!has_tracer(text), "{text}");
    }
    // The name of a program is its own text.
    assert!(!has_tracer(&status("0").replace("app", "TracerPid:\t7")));
}

#[test]
fn nothing_traces_this_test() {
    assert!(!rt_debugger_attached());
}
