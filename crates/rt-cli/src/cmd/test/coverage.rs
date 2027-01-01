//! `rt test --coverage`: how many times each line, function and way of a branch of the project ran. The build
//! leaves a list with the number of the first place of each module, and each process says how many times it went through
//! each number.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use rt_project::analysis::{is_typescript, source_files};
use rt_project::project::Project;
use rtc_diag::source_map::LineIndex;
use rtc_lower::coverage::{CountedModule, Coverage, Place};
use rtc_syntax::parse::{FileKind, parse_file};
use rtc_types::ir::Program;

/// What ends the name of a file that has no code of the program.
const NOT_CODE: [&str; 6] = [".test.ts", ".test.tsx", ".bench.ts", ".bench.tsx", ".d.ts", ".d.mts"];
/// The folder of the code.
const SOURCES: &str = "src";

/// How many times a program went through each place, by its number.
pub type Counts = HashMap<u32, u64>;

/// Adds what a process says, `number:times` with a space between two.
pub fn add(counts: &mut Counts, said: &str) {
    for pair in said.split_whitespace() {
        let Some((number, times)) = pair.split_once(':') else { continue };
        if let (Ok(number), Ok(times)) = (number.parse(), times.parse::<u64>()) {
            let count: &mut u64 = counts.entry(number).or_default();
            *count = count.saturating_add(times);
        }
    }
}

/// The number of the first place of each module of `program`, one in each line with the path of the module.
#[must_use]
pub fn starts(program: &Program) -> String {
    let coverage = Coverage::of(program);
    coverage.modules.iter().map(|module| format!("{} {}\n", module.start, module.name)).collect::<Vec<_>>().concat()
}

/// A part of the code and how many of it ran.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Share {
    /// How many ran at least once.
    pub ran: usize,
    /// How many there are.
    pub all: usize,
}

impl Share {
    fn of(counts: impl Iterator<Item = u64>) -> Self {
        counts
            .fold(Self::default(), |share, count| Self { ran: share.ran + usize::from(count > 0), all: share.all + 1 })
    }

    fn with(self, other: Self) -> Self {
        Self { ran: self.ran + other.ran, all: self.all + other.all }
    }

    /// The percentage with one decimal, rounded down, so that only what is whole is `100.0`; nothing of nothing is all
    /// of it.
    #[must_use]
    pub fn percent(self) -> String {
        let tenths = (self.ran * 1000).checked_div(self.all).unwrap_or(1000);
        format!("{}.{}", tenths / 10, tenths % 10)
    }
}

/// A function of a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FunctionCount {
    /// Its name.
    pub name: String,
    /// The line where it starts, from 1.
    pub line: u32,
    /// How many times it was called.
    pub count: u64,
}

/// A branch of a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BranchCount {
    /// The line where it starts, from 1.
    pub line: u32,
    /// How many times it went each way.
    pub ways: Vec<u64>,
}

/// What ran of a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileCoverage {
    /// Its path in the project.
    pub path: String,
    /// Its text.
    pub text: String,
    /// The lines where a statement starts, with how many times it ran: that of the statement that ran the most.
    pub lines: BTreeMap<u32, u64>,
    /// Its functions.
    pub functions: Vec<FunctionCount>,
    /// Its branches.
    pub branches: Vec<BranchCount>,
}

impl FileCoverage {
    fn of(module: &CountedModule, text: String, counts: &Counts) -> Self {
        let index = LineIndex::new(&text);
        let line = |at: u32| index.position(at).line;
        let count = |place: &Place| counts.get(&place.number).copied().unwrap_or(0);
        let mut lines = BTreeMap::new();
        for place in &module.statements {
            let most = lines.entry(line(place.at)).or_insert(0);
            *most = count(place).max(*most);
        }
        let functions = module.functions.iter().map(|function| FunctionCount {
            name: function.name.clone(),
            line: line(function.place.at),
            count: count(&function.place),
        });
        let functions = functions.collect();
        let branches = module.branches.iter();
        let branches =
            branches.map(|branch| BranchCount { line: line(branch.at), ways: branch.ways.iter().map(count).collect() });
        let branches = branches.collect();
        Self { path: module.name.clone(), lines, functions, branches, text }
    }

    /// Its lines, its functions and the ways of its branches.
    #[must_use]
    pub fn shares(&self) -> [Share; 3] {
        [
            Share::of(self.lines.values().copied()),
            Share::of(self.functions.iter().map(|function| function.count)),
            Share::of(self.branches.iter().flat_map(|branch| branch.ways.iter().copied())),
        ]
    }
}

/// The shares of several files together.
#[must_use]
pub fn total(files: &[FileCoverage]) -> [Share; 3] {
    files.iter().fold([Share::default(); 3], |all, file| {
        let shares = file.shares();
        [0, 1, 2].map(|at| all[at].with(shares[at]))
    })
}

/// What ran of each file of the code of a project, by path; `starts` is what the build left. Nothing ran of one that no
/// test reaches.
///
/// # Errors
///
/// A file that cannot be read.
pub fn files(project: &Project, starts: &str, counts: &Counts) -> Result<Vec<FileCoverage>, String> {
    let known: Vec<(u32, &str)> = starts
        .lines()
        .filter_map(|line| line.split_once(' '))
        .filter_map(|(at, path)| Some((at.parse().ok()?, path)))
        .collect();
    let reached: HashSet<&str> = known.iter().map(|(_, path)| *path).collect();
    let mut all = Vec::new();
    source_files(&project.folder.join(SOURCES), Path::new(SOURCES), &mut all);
    let others = all.iter().filter(|path| !reached.contains(path.as_str())).map(|path| (None, path.as_str()));
    let mut files: Vec<(Option<u32>, &str)> = known.iter().map(|(at, path)| (Some(*at), *path)).chain(others).collect();
    files.retain(|(_, path)| is_code(path));
    files.sort_by_key(|(_, path)| *path);
    let none = Counts::new();
    let read = |(start, path): (Option<u32>, &str)| {
        let bytes =
            std::fs::read(project.folder.join(path)).map_err(|error| format!("cannot read `{path}`: {error}"))?;
        let kind = if path.ends_with('x') { FileKind::Tsx } else { FileKind::Ts };
        let parsed = parse_file(&bytes, kind).program.ok_or_else(|| format!("`{path}` has errors of syntax"))?;
        let module = CountedModule::of(path, &parsed, start.unwrap_or(0));
        let text = String::from_utf8_lossy(&bytes).into_owned();
        Ok(FileCoverage::of(&module, text, if start.is_some() { counts } else { &none }))
    };
    files.into_iter().map(read).collect()
}

/// Whether the file at `path` is code of the program: neither a test, nor what `rt test` writes, nor a style sheet or
/// another file that a module imports.
fn is_code(path: &str) -> bool {
    let is_typescript = is_typescript(Path::new(path));
    is_typescript && path.starts_with(&format!("{SOURCES}/")) && !NOT_CODE.iter().any(|end| path.ends_with(end))
}

#[cfg(test)]
pub(super) mod tests {
    use super::{Counts, FileCoverage, Share, add, is_code, total};
    use rtc_lower::coverage::CountedModule;
    use rtc_syntax::parse::{FileKind, parse_file};

    const TEXT: &str = "export function size(value: number): string {\n  if (value > 3) return \"large\";\n  \
                        return value === 0 ? \"none\" : \"small\";\n}\n\nconst unused = () => 1;\n";

    pub(in crate::cmd::test) fn example() -> FileCoverage {
        let parsed = parse_file(TEXT.as_bytes(), FileKind::Ts).program.expect("a module");
        let module = CountedModule::of("src/size.ts", &parsed, 10);
        let number = |at: usize| module.statements[at].number;
        let [large, none] = [module.branches[0].ways[0].number, module.branches[1].ways[0].number];
        let mut counts = Counts::new();
        add(&mut counts, &format!("{}:3 {}:2 {large}:1", module.functions[0].place.number, number(0)));
        add(&mut counts, &format!("{}:1 {}:2 {none}:2 wrong 1: :2", number(0), number(2)));
        FileCoverage::of(&module, TEXT.to_owned(), &counts)
    }

    #[test]
    fn the_counts_of_the_processes_are_added_by_place() {
        let file = example();
        assert_eq!(file.lines.into_iter().collect::<Vec<_>>(), [(2, 3), (3, 2), (6, 0)]);
        let functions: Vec<_> = file.functions.iter().map(|one| (one.name.as_str(), one.line, one.count)).collect();
        assert_eq!(functions, [("size", 1, 3), ("unused", 6, 0)]);
        let branches: Vec<_> = file.branches.into_iter().map(|one| (one.line, one.ways)).collect();
        assert_eq!(branches, [(2, vec![1, 0]), (3, vec![2, 0])]);
    }

    #[test]
    fn a_share_is_whole_only_when_everything_ran() {
        let shares = total(&[example(), example()]);
        assert_eq!(shares, [Share { ran: 4, all: 6 }, Share { ran: 2, all: 4 }, Share { ran: 4, all: 8 }]);
        assert_eq!(shares.map(Share::percent), ["66.6", "50.0", "50.0"]);
        assert_eq!(Share { ran: 9999, all: 10_000 }.percent(), "99.9");
        assert_eq!(Share::default().percent(), "100.0");
    }

    #[test]
    fn the_tests_are_no_code() {
        assert!(is_code("src/a.ts") && is_code("src/ui/a.tsx"));
        assert!(!is_code("src/a.test.ts") && !is_code("tests/a.ts") && !is_code(".rt/test/main.ts"));
        // What a module imports and is no code: a style sheet, a page of content.
        assert!(!is_code("src/styles/site.css") && !is_code("src/content/one.md"));
    }
}
