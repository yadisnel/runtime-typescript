//! The corpus of the rules (063 SC-002): each rule has a folder with a program where it finds something, marked on each
//! line with `// finds lint::<name>`, and one where no rule does. `fixed` is the first file of the wrong program with
//! its rewrites made. The examples of the pages of the catalogue run the same way, and what the terminal prints for the
//! wrong one is in `crates/rtc-tests/catalogue/lint` (016 SC-001); `RT_CATALOGUE_BLESS=1` writes it again.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use rt_lint::{SourceFile, lint};
use rtc_diag::examples::{examples, files};
use rtc_diag::{Code, Diagnostic, Edit, Report, Source, fix, terminal};
use rtc_syntax::parse::{FileKind, PARSER_STACK, parse_file};
use rtc_syntax::source_map::LineIndex;
use rtc_types::{Checked, File, Linked, check_linked};

type Files = Vec<(String, String)>;

fn folder(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join(name)
}

fn text(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// The modules of `rt:` the programs import, which belong to other specifications.
fn stubs() -> Files {
    ["auth", "cache", "crypto", "http", "metrics", "sql", "test", "text", "ui"]
        .into_iter()
        .map(|name| (format!("rt:{name}"), text(&folder("stubs").join(format!("{name}.ts")))))
        .collect()
}

/// The place in `files` of what a specifier of the file `from` names.
fn target(files: &Files, from: &str, specifier: &str) -> Option<usize> {
    let relative = specifier.strip_prefix("./").map(|name| {
        let folder = from.rsplit_once('/').map_or("", |(folder, _)| folder);
        [format!("{folder}/{name}.ts"), format!("{folder}/{name}.tsx")]
    });
    files.iter().position(|(path, text)| {
        path == specifier
            || relative.as_ref().is_some_and(|names| names.contains(path))
            || (specifier.starts_with("c:") && text.contains(&format!("declare module \"{specifier}\"")))
    })
}

fn kind(path: &str) -> FileKind {
    let is_page = Path::new(path).extension().is_some_and(|extension| extension == "tsx");
    match path {
        _ if path.ends_with(".d.ts") => FileKind::Dts,
        _ if is_page => FileKind::Tsx,
        _ => FileKind::Ts,
    }
}

/// The specifiers of a text, between quotes after `from` or `import`.
fn specifiers(text: &str) -> impl Iterator<Item = &str> {
    text.lines().filter(|line| line.starts_with("import ") || line.starts_with("export ")).filter_map(|line| {
        let (_, rest) = line.split_once(" from \"").or_else(|| line.split_once("import \""))?;
        rest.split('"').next()
    })
}

fn links(files: &Files, at: usize) -> HashMap<&str, usize> {
    let (path, text) = &files[at];
    specifiers(text).filter_map(|name| Some((name, target(files, path, name)?))).collect()
}

fn check(files: &Files) -> Checked {
    let program = files.iter().enumerate().map(|(at, (path, text))| {
        let parsed = parse_file(text.as_bytes(), kind(path));
        assert!(parsed.diagnostics.is_empty(), "{path}: {:?}\n{text}", parsed.diagnostics);
        // The declarations of a C library are its module (060): the checker finds them by the name.
        let own = links(files, at).into_iter().filter(|(name, _)| !name.starts_with("c:"));
        let imports = own.map(|(name, target)| (name.to_owned(), target)).collect();
        Linked { file: File { name: path.strip_prefix("src/").unwrap_or(path), text }, module: parsed.program, imports }
    });
    check_linked(program.collect(), "")
}

/// What the rules find in the project of `files`, whose first one is its entry point; its type errors if it has any.
fn found(files: &Files) -> Result<Vec<Diagnostic>, String> {
    let checked = check(files);
    let own = |path: &str| !path.starts_with("rt:");
    let wrong: Vec<String> = checked
        .diagnostics
        .iter()
        .map(|d| format!("{}:{}: {} {}", files[d.file].0, d.start, d.code, d.message))
        .collect();
    if !wrong.is_empty() {
        return Err(wrong.join("\n"));
    }
    let sources: Vec<SourceFile<'_>> = files
        .iter()
        .enumerate()
        .filter(|(_, (path, _))| own(path))
        .map(|(at, (path, text))| SourceFile {
            file: at,
            source: at,
            path,
            text,
            entry: at == 0 || path.starts_with("scripts/"),
            imports: links(files, at),
        })
        .collect();
    Ok(lint(&checked.program, &sources))
}

/// The codes the lines of a program are marked with: the file, the line and the code of each.
fn marks(files: &Files) -> Vec<(String, u32, String)> {
    let mut out = Vec::new();
    for (path, text) in files {
        for (line, number) in text.lines().zip(1..) {
            // Inside JSX a mark is a block comment.
            let marks = line.split("// finds ").flat_map(|part| part.split("/* finds ")).skip(1);
            let codes = marks.filter_map(|mark| mark.split_whitespace().next()).map(str::to_owned);
            out.extend(codes.map(|code| (path.clone(), number, code)));
        }
    }
    out.sort();
    out
}

fn places(files: &Files, found: &[Diagnostic]) -> Vec<(String, u32, String)> {
    let place = |d: &Diagnostic| {
        let span = d.primary.as_ref().expect("a place").span;
        let (path, text) = &files[span.file];
        (path.clone(), LineIndex::new(text).position(span.start).line, d.code.to_owned())
    };
    let mut out: Vec<_> = found.iter().map(place).collect();
    out.sort();
    out
}

fn program(path: &Path) -> Files {
    let mut files = files(&text(path).lines().collect::<Vec<&str>>());
    if path.extension().is_some_and(|extension| extension == "tsx") {
        "src/main.tsx".clone_into(&mut files[0].0);
    }
    files.extend(stubs());
    files
}

/// Runs `body` with the stack the parser asks for.
fn deep(body: impl FnOnce() -> Vec<String> + Send + 'static) {
    let thread = std::thread::Builder::new().stack_size(PARSER_STACK).spawn(body).expect("a thread");
    let failures = thread.join().expect("no panic");
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

fn program_of(rule: &Path, name: &str) -> Option<PathBuf> {
    [rule.join(format!("{name}.ts")), rule.join(format!("{name}.tsx"))].into_iter().find(|path| path.exists())
}

fn rules() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> =
        fs::read_dir(folder("corpus")).expect("the corpus").map(|entry| entry.expect("an entry").path()).collect();
    out.sort();
    out
}

fn name(rule: &Path) -> String {
    format!("lint::{}", rule.file_name().expect("a name").to_string_lossy())
}

#[test]
fn each_rule_finds_its_marks_and_nothing_in_the_right_program() {
    deep(|| {
        let mut failures = Vec::new();
        for rule in rules() {
            for wrong in [true, false] {
                let path = program_of(&rule, if wrong { "wrong" } else { "right" }).expect("both programs");
                let files = program(&path);
                let found = match found(&files) {
                    Ok(found) => found,
                    Err(error) => {
                        failures.push(format!("{}\n{error}", path.display()));
                        continue;
                    }
                };
                let (want, got) = (marks(&files), places(&files, &found));
                if want.iter().any(|mark| mark.2 == name(&rule)) != wrong || want != got {
                    failures.push(format!("{}\nwant {want:?}\ngot  {got:?}", path.display()));
                }
            }
        }
        failures
    });
}

#[test]
fn the_rewrites_of_a_rule_give_its_fixed_program() {
    deep(|| {
        let mut failures = Vec::new();
        for rule in rules() {
            let files = program(&program_of(&rule, "wrong").expect("a program"));
            let edits: Vec<Edit> = found(&files).unwrap_or_default().into_iter().flat_map(|d| d.edits).collect();
            assert!(edits.iter().all(|edit| edit.span.file == 0), "{}: the first file has them", name(&rule));
            let Some(fixed) = program_of(&rule, "fixed") else {
                assert!(edits.is_empty(), "{} has rewrites and no fixed program", name(&rule));
                continue;
            };
            let got = fix::apply(&files[0].1, &edits).expect("edits that do not meet").text;
            if got != text(&fixed) {
                failures.push(format!("{}:\n{got}", name(&rule)));
            }
        }
        failures
    });
}

#[test]
fn every_rule_of_the_catalogue_has_its_programs() {
    let in_catalogue: Vec<&str> = Code::all().map(Code::name).filter(|name| name.starts_with("lint::")).collect();
    assert_eq!(rules().iter().map(|rule| name(rule)).collect::<Vec<_>>(), in_catalogue);
}

/// What is wrong with the output of the example of a page.
fn printed(code: Code, files: &Files, found: Vec<Diagnostic>) -> Option<String> {
    let sources: Vec<Source> = files.iter().map(|(path, text)| Source::project(path, text)).collect();
    let output = terminal::render(&Report::new(found), &sources, false);
    let name = code.name().strip_prefix("lint::").expect("a rule");
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../rtc-tests/catalogue/lint");
    let path = folder.join(format!("{name}.expected"));
    if std::env::var_os("RT_CATALOGUE_BLESS").is_some() {
        fs::create_dir_all(&folder).expect("the folder");
        fs::write(&path, &output).expect("the output");
    }
    (fs::read_to_string(&path).ok().as_ref() != Some(&output)).then(|| format!("{}\n{output}", path.display()))
}

#[test]
fn the_examples_of_each_page_do_what_the_page_states() {
    deep(|| {
        let mut failures = Vec::new();
        for code in Code::all().filter(|code| code.name().starts_with("lint::")) {
            let pair = examples(code.page());
            assert_eq!(pair.iter().map(|e| e.wrong).collect::<Vec<_>>(), [true, false], "{}", code.name());
            for mut example in pair {
                example.files.extend(stubs());
                let found = found(&example.files);
                let codes = found.as_ref().map(|found| found.iter().map(|d| d.code).collect());
                let want: Vec<&str> = if example.wrong { vec![code.name()] } else { Vec::new() };
                if codes != Ok(want) {
                    failures.push(format!("{}: {codes:?}", code.name()));
                } else if example.wrong {
                    failures.extend(printed(code, &example.files, found.unwrap_or_default()));
                }
            }
        }
        failures
    });
}

/// Each function of a chain calls twice the one before: the calls of the last one are 2^64, and the functions are 64.
#[test]
fn a_function_called_by_many_paths_is_followed_once() {
    deep(|| {
        let mut text = "import { draftMode } from \"rt:cache\";\nimport type { Ctx } from \"rt:http\";\ndeclare const ctx: Ctx;\nexport function step0(n: number): number {\n  draftMode(ctx).enable();\n  return n;\n}\n".to_owned();
        let step = |at: usize| {
            let before = at - 1;
            format!(
                "export function step{at}(n: number): number {{\n  return step{before}(n) + step{before}(n + 1);\n}}\n"
            )
        };
        text += &(1..=64).map(step).collect::<String>();
        text += "export function first(n: number): number {\n  return step64(n); // finds lint::draft-mode-unprotected\n}\n";
        text += "export function second(n: number): number {\n  return step64(n); // finds lint::draft-mode-unprotected\n}\n";
        let mut files = vec![("src/main.ts".to_owned(), text)];
        files.extend(stubs());
        let mut got = places(&files, &found(&files).expect("no type error"));
        got.dedup();
        assert_eq!(got, marks(&files));
        Vec::new()
    });
}

/// The patterns of the corpus of 056 (`rt-regex/tests/redos`), as literals of a module, one on each line.
fn literals(corpus: &str) -> Files {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../rt-regex/tests/redos").join(format!("{corpus}.txt"));
    let corpus = text(&path);
    let lines = corpus.lines().filter(|line| !line.starts_with('#')).zip(1..).map(|(line, number)| {
        let mut fields = line.split('\t');
        let (flags, pattern) = (fields.next().expect("the flags"), fields.next().expect("the pattern"));
        format!("export const p{number} = /{pattern}/{};\n", flags.replace('-', ""))
    });
    vec![("src/main.ts".to_owned(), lines.collect())]
}

#[test]
fn the_redos_corpus_is_found_whole() {
    deep(|| {
        let (exponential, safe) = (literals("exponential"), literals("safe"));
        let lines = u32::try_from(exponential[0].1.lines().count()).expect("a few lines");
        let place = |line| ("src/main.ts".to_owned(), line, "lint::regex-redos".to_owned());
        let got = places(&exponential, &found(&exponential).expect("no type error"));
        assert_eq!(got, (1..=lines).map(place).collect::<Vec<_>>());
        assert_eq!(places(&safe, &found(&safe).expect("no type error")), Vec::new());
        Vec::new()
    });
}
