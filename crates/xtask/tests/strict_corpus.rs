//! The rejected programs of the strict suite (003 FR-004, SC-003) against the terminal format of 016: every
//! `rejected/<name>.expected` starts with its code, `error[strict::<name>]: ` or the `num::` one of `num-<name>`, its `-->` line points into `src/main.ts`, the source
//! line it shows is that line of the program, its carets start at the column the `-->` line gives and stay within the
//! line, and a `= help:` line follows. The runner compares the compiler's text with these files byte for byte, so a
//! mistake here would hold the compiler to a wrong expectation.

use std::path::PathBuf;

fn rejected() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../rtc-tests/strict/rejected")
}

/// Checks one `.expected` against its program; the reason it is malformed otherwise.
fn check(name: &str, expected: &str, program: &dyn Fn(&str) -> Option<String>) -> Result<(), String> {
    let lines: Vec<&str> = expected.lines().collect();
    let head = format!("error[{}]: ", xtask::strict_suite::code_of(name));
    if !lines.first().is_some_and(|l| l.starts_with(&head) && l.len() > head.len()) {
        return Err(format!("the first line is not `{head}<message>`"));
    }
    let arrow =
        lines.get(1).map(|l| l.trim_start()).and_then(|l| l.strip_prefix("--> src/")).ok_or("no `--> src/` line")?;
    let (file, position) = arrow.split_once(':').ok_or("no line")?;
    let program = program(file).ok_or_else(|| format!("the program has no module {file}"))?;
    let (line, column) = position.split_once(':').ok_or("no column")?;
    let (line, column): (usize, usize) =
        (line.parse().map_err(|_| "bad line")?, column.parse().map_err(|_| "bad column")?);
    let source = program.lines().nth(line - 1).ok_or("the line is past the end of the program")?;
    let gutter = line.to_string().len();
    let shown = lines
        .get(3)
        .and_then(|l| l.strip_prefix(&format!("{line} | ")))
        .ok_or("the fourth line is not the source line")?;
    if shown != source {
        return Err(format!("shows {shown:?}, the program has {source:?}"));
    }
    let carets =
        lines.get(4).and_then(|l| l.strip_prefix(&format!("{} | ", " ".repeat(gutter)))).ok_or("no caret line")?;
    let start = carets.find('^').ok_or("no carets")?;
    let width = carets[start..].chars().take_while(|c| *c == '^').count();
    if start + 1 != column || start + width > source.chars().count() {
        return Err(format!(
            "carets at {}..{} for column {column} of a line of {}",
            start + 1,
            start + width,
            source.len()
        ));
    }
    if !lines.iter().any(|l| l.trim_start().starts_with("= help: ")) {
        return Err("no `= help:` line".to_owned());
    }
    Ok(())
}

#[test]
fn every_expected_diagnostic_points_at_its_program() {
    let mut checked = 0;
    for entry in std::fs::read_dir(rejected()).expect("the rejected folder").flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_suffix(".expected")) else {
            continue;
        };
        let expected = std::fs::read_to_string(&path).expect("the expected file");
        // A program of several modules is a folder, whose `main.ts` is `src/main.ts`.
        let folder = rejected().join(name);
        let program = |file: &str| {
            let path = if folder.is_dir() {
                folder.join(file)
            } else if file == "main.ts" {
                rejected().join(format!("{name}.ts"))
            } else {
                return None;
            };
            std::fs::read_to_string(path).ok()
        };
        if let Err(reason) = check(name, &expected, &program) {
            panic!("{name}.expected: {reason}");
        }
        let fixed_file = rejected().join(format!("{name}.fixed.ts"));
        let fixed_folder = rejected().join(format!("{name}.fixed/main.ts"));
        assert!(fixed_file.is_file() || fixed_folder.is_file(), "{name} has no .fixed.ts and no .fixed/main.ts");
        checked += 1;
    }
    assert!(checked >= 23, "only {checked} rejected programs");
}

#[test]
fn a_malformed_expected_file_is_caught() {
    let program = |file: &str| (file == "main.ts").then(|| "// milestone: M0\nvar count = 0;\n".to_owned());
    let good =
        "error[strict::var]: m\n --> src/main.ts:2:1\n  |\n2 | var count = 0;\n  | ^^^ label\n  |\n  = help: h\n";
    assert_eq!(check("var", good, &program), Ok(()));
    assert!(check("any", good, &program).is_err());
    assert!(check("var", &good.replace("2:1", "2:2"), &program).is_err());
    assert!(check("var", &good.replace("var count = 0;\n  |", "let count = 0;\n  |"), &program).is_err());
    assert!(check("var", &good.replace("  = help: h\n", ""), &program).is_err());
    assert!(check("var", &good.replace("src/main.ts", "src/other.ts"), &program).is_err());
}
