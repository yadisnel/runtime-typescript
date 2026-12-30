use std::os::unix::process::ExitStatusExt as _;
use std::path::{Path, PathBuf};
use std::process::ExitStatus;

use rt_project::assets::Style;
use rtc_diag::{Diagnostic, Report, Source};

use super::{Styles, Wrong, debugger, framed, is_read, options, place, restyled, told, url};
use crate::args::{Invocation, parse};
use crate::commands::{Output, exit};
use crate::dev::process::Options;

fn invocation(line: &str) -> Invocation {
    let words: Vec<String> = line.split_whitespace().map(str::to_owned).collect();
    parse(&words).expect("a command")
}

#[test]
fn the_program_runs_as_the_command_line_says() {
    assert_eq!(options(&invocation("dev")), Ok(Options::default()));
    let all = options(&invocation("dev --port 8080 --host :: --cores 2 --inspect -- --seed x"));
    let expected = Options {
        project: None,
        port: Some(8080),
        host: Some("::".to_owned()),
        cores: Some(2),
        is_inspected: true,
        arguments: vec!["--seed".to_owned(), "x".to_owned()],
    };
    assert_eq!(all, Ok(expected));
    let wrong = options(&invocation("dev --host here")).expect_err("no address");
    assert_eq!(wrong.code, exit::USAGE);
    assert!(wrong.err.contains("not `here`"), "{}", wrong.err);
}

#[test]
fn the_url_is_one_that_a_browser_can_open() {
    let of = |host: &str| url((host.parse().expect("an address"), 80));
    for host in ["0.0.0.0", "::", "127.0.0.1", "::1"] {
        assert_eq!(of(host), "http://localhost:80/");
    }
    assert_eq!(
        (of("192.0.2.1"), of("2001:db8::1")),
        ("http://192.0.2.1:80/".into(), "http://[2001:db8::1]:80/".into())
    );
    let given = place(&invocation("dev -C /nowhere --port 81 --host 192.0.2.1"));
    assert_eq!(url(given), "http://192.0.2.1:81/");
}

#[test]
fn a_failure_without_a_place_has_its_message() {
    let wrong = Wrong::plain(Output::error("no `rt.toml`", exit::FAILURE));
    let object = wrong.diagnostics[0].as_object().expect("an object");
    let text = |name| object.get(name).and_then(|value| value.as_str());
    assert_eq!((text("severity"), text("message")), (Some("error"), Some("no `rt.toml`")));
    assert_eq!(text("frame"), Some("error: no `rt.toml`"));
}

#[test]
fn each_diagnostic_has_the_text_of_the_terminal() {
    let sources = [Source::project("src/main.ts", "let a = b;\n")];
    let found = ["b", "a"].map(|name| Diagnostic::error("type::not-assignable", format!("no `{name}`")));
    let report = Report::new(found.to_vec());
    let framed = framed(&report, &sources);
    assert_eq!(framed.len(), 2);
    for (value, diagnostic) in framed.iter().zip(&report.diagnostics) {
        let frame = value.get("frame").and_then(|frame| frame.as_str()).expect("a frame");
        assert!(frame.contains(&diagnostic.message) && !frame.contains('\u{1b}'), "{frame}");
        assert_eq!(value.get("code").and_then(|code| code.as_str()), Some("type::not-assignable"));
    }
}

#[test]
fn what_the_program_reads_at_its_start_starts_it_again() {
    let read = ["/app/rt.config.toml", "/app/rt.config.development.toml", "/app/migrations/0001_users.up.sql"];
    assert!(read.iter().all(|path| is_read(Path::new(path))));
    assert!(!["/app/src/main.ts", "/app/rt.toml", "/app/assets/a.css"].iter().any(|path| is_read(Path::new(path))));
}

#[test]
fn a_person_reads_how_a_process_ended() {
    assert_eq!(told(ExitStatus::from_raw(78 << 8)), "the code 78");
    assert_eq!(told(ExitStatus::from_raw(11)), "the signal 11");
}

#[test]
fn the_debugger_gets_the_printers_and_the_program() {
    let text = debugger(Path::new("/app/.rt/cache/dev/app"));
    assert!(text.contains("rt_gdb.py' -ex 'target remote 127.0.0.1:9229' '/app/.rt/cache/dev/app'"), "{text}");
}

#[test]
fn only_the_text_of_a_style_sheet_leaves_the_pages_as_they_are() {
    let styles = |sheets: &[(&str, &str, &str)]| -> Styles {
        let style = |address: &str, module: &str| Style { address: address.to_owned(), module: module.to_owned() };
        sheets.iter().map(|(path, address, module)| ((*path).to_owned(), style(address, module))).collect()
    };
    let paths = |paths: &[&str]| paths.iter().map(PathBuf::from).collect::<Vec<_>>();
    let before = styles(&[("a.css", "a1", ""), ("b.module.css", "b1", "x")]);
    let after = styles(&[("a.css", "a2", ""), ("b.module.css", "b1", "x")]);
    let moved = Some(vec![("a1".to_owned(), "a2".to_owned())]);
    assert_eq!(restyled(&before, &after, &paths(&["/p/a.css"])), moved);
    assert_eq!(restyled(&before, &after, &paths(&["/p/a.css", "/p/part.CSS"])), moved);
    // The program may be another one too.
    assert_eq!(restyled(&before, &after, &paths(&["/p/a.css", "/p/main.ts"])), None);
    // The pages have the names of the classes.
    let renamed = styles(&[("a.css", "a1", ""), ("b.module.css", "b2", "y")]);
    assert_eq!(restyled(&before, &renamed, &paths(&["/p/b.module.css"])), None);
    let fewer = styles(&[("a.css", "a2", "")]);
    assert_eq!(restyled(&before, &fewer, &paths(&["/p/a.css"])), None);
    assert_eq!(restyled(&before, &before, &paths(&["/p/a.css"])), None);
}
