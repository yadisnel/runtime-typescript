//! The arguments of `rt`, its exit codes and the commands that need no project (040 FR-001 to FR-003, 016 FR-006).

use rt_cli::args::{Color, Invocation, parse};
use rt_cli::commands::{COMMANDS, Output, exit, run};
use rtc_diag::Code;

fn words(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_owned).collect()
}

fn rt(line: &str) -> Output {
    run(&words(line))
}

fn invocation(line: &str) -> Invocation {
    parse(&words(line)).unwrap_or_else(|error| panic!("{error:?}"))
}

/// The message of a usage error, and the help it names.
fn usage(line: &str) -> (String, String) {
    let output = rt(line);
    assert_eq!((output.code, output.out.as_str()), (exit::USAGE, ""), "{line}");
    let (message, help) = output.err.split_once("\n\n").expect("a message and a help");
    let message = message.strip_prefix("error: ").expect("an error").to_owned();
    (message, help.trim_start_matches("See `").trim_end_matches("`.\n").to_owned())
}

#[test]
fn explain_prints_the_page_of_every_code() {
    for code in Code::all() {
        let output = rt(&format!("explain {}", code.name()));
        assert_eq!((output.code, output.err.as_str()), (exit::SUCCESS, ""), "{}", code.name());
        assert!(output.out.starts_with(&format!("{}: {}\n", code.name(), code.summary())), "{}", output.out);
        assert!(output.out.contains(code.page()) && output.out.contains(code.help()), "{}", output.out);
    }
}

#[test]
fn explain_lists_every_code_once() {
    let output = rt("explain --list");
    let names: Vec<&str> = output.out.lines().filter_map(|line| line.split_whitespace().next()).collect();
    assert_eq!(names, Code::all().map(Code::name).collect::<Vec<_>>());
    assert_eq!(output.code, exit::SUCCESS);
}

#[test]
fn explain_says_what_is_missing() {
    let help = "rt help explain".to_owned();
    assert_eq!(usage("explain"), ("`rt explain` needs a code, such as `strict::any`".to_owned(), help.clone()));
    let near = "there is no code `strict::anyy`; the nearest: `strict::any`".to_owned();
    assert_eq!(usage("explain strict::anyy"), (near, help.clone()));
    assert_eq!(usage("explain nothing-like-it"), ("there is no code `nothing-like-it`".to_owned(), help.clone()));
    let both = "`--list` prints every code; leave out `strict::any`".to_owned();
    assert_eq!(usage("explain --list strict::any"), (both, help));
}

#[test]
fn explain_gives_the_equivalent_of_an_api() {
    let output = rt("explain --from useState");
    let start = "useState, React.useState (React)\n\nIn rt: `signal` of `rt:ui`\n\n";
    assert!(
        output.out.starts_with(start) && output.out.contains("\n\n  import { island, signal } from \"rt:ui\";\n"),
        "{output:?}"
    );
    assert_eq!((output.code, output.err.as_str()), (exit::SUCCESS, ""));
    for same in ["React.useState", "useState()", "usestate"] {
        assert_eq!(rt(&format!("explain --from={same}")), output, "{same}");
    }
}

#[test]
fn explain_from_says_what_is_wrong() {
    let message = |line: &str| usage(line).0;
    let near = "there is no equivalence for `useSttae`; the nearest: `useState`";
    assert_eq!(message("explain --from useSttae"), near);
    assert_eq!(message("explain --from nothing-like-it"), "there is no equivalence for `nothing-like-it`");
    let extra = "`--from` prints an equivalence; leave out `strict::any`";
    assert_eq!(message("explain --from useState strict::any"), extra);
    assert_eq!(message("explain --from useState --list"), "`--from` prints an equivalence; leave out `--list`");
}

#[test]
fn the_version_is_a_command_and_an_option() {
    let expected = Output::text(format!("rt {}\n", env!("CARGO_PKG_VERSION")));
    for line in ["version", "--version", "-V"] {
        assert_eq!(rt(line), expected, "{line}");
    }
}

#[test]
fn the_general_help_names_every_command() {
    let help = rt("");
    assert_eq!(help.code, exit::SUCCESS);
    let width = COMMANDS.iter().map(|spec| spec.name.len()).max().expect("commands");
    for spec in COMMANDS {
        assert!(help.out.contains(&format!("  {:width$}  {}\n", spec.name, spec.summary)), "{}", help.out);
    }
    for line in ["help", "--help", "-h", "--quiet"] {
        assert_eq!(rt(line), help, "{line}");
    }
}

#[test]
fn the_help_of_a_command_shows_its_options() {
    let help = rt("help explain");
    let start = "\
Explain a diagnostic code, with a program that has the error and one that does not.

Usage: rt explain <code>

Options:
  --list        print every code with its summary
  --from <api>  print what an API of another framework is in rt

Options of every command:
  --quiet                      print errors only
";
    assert!(help.out.starts_with(start), "{}", help.out);
    assert_eq!(rt("explain --help"), help);
    assert_eq!(rt("explain -h strict::any"), help);
    assert!(rt("help version").out.contains("Usage: rt version\n\nOptions of every command:\n"));
}

#[test]
fn an_unknown_command_or_option_suggests_the_nearest() {
    let of = |message: &str, help: &str| (message.to_owned(), help.to_owned());
    assert_eq!(usage("explian"), of("`rt` has no command `explian`; did you mean `explain`?", "rt help"));
    assert_eq!(usage("help xyzzy"), of("`rt` has no command `xyzzy`", "rt help"));
    assert_eq!(usage("--quite"), of("`rt` has no option `--quite`; did you mean `--quiet`?", "rt help"));
    assert_eq!(
        usage("explain --lst"),
        of("`rt explain` has no option `--lst`; did you mean `--list`?", "rt help explain")
    );
    assert_eq!(usage("version now"), of("`rt version` does not take the argument `now`", "rt help version"));
    assert_eq!(usage("--version=1"), of("`rt` has no option `--version`", "rt help"));
}

#[test]
fn the_values_of_the_options_are_checked() {
    let message = |line: &str| usage(line).0;
    assert_eq!(message("version --color"), "`--color` needs a value: auto|always|never");
    assert_eq!(message("version --color=red"), "`--color` is one of auto, always, never, not `red`");
    assert_eq!(message("version --quiet=1"), "`--quiet` takes no value");
    for jobs in ["0", "x", "-1", "65536"] {
        assert_eq!(
            message(&format!("version --jobs {jobs}")),
            format!("`--jobs` is a number from 1 to 65535, not `{jobs}`")
        );
    }
}

#[test]
fn the_global_options_go_before_or_after_the_command() {
    let before = invocation("--color never -C app --jobs 4 --frozen version");
    let after = invocation("version --color=never -C app --jobs=4 --frozen");
    for given in [before, after] {
        assert_eq!((given.command.name, given.color()), ("version", Color::Never));
        assert_eq!((given.value("-C"), given.value("--jobs")), (Some("app"), Some("4")));
        assert!(given.offline() && given.locked() && !given.has("--quiet"));
    }
    assert_eq!(invocation("version --color never --color always").color(), Color::Always);
    let plain = invocation("version");
    assert_eq!((plain.color(), plain.offline(), plain.locked()), (Color::Auto, false, false));
    assert!(invocation("version --offline").offline());
    assert!(invocation("version --locked").locked());
}

#[test]
fn what_follows_two_hyphens_is_left_as_it_is() {
    let given = invocation("explain strict::any -- --list -x");
    assert_eq!((given.arguments, given.rest), (words("strict::any"), words("--list -x")));
}
