//! What `rt test --coverage` writes in `.rt/coverage`: `lcov.info`, that editors and services of coverage read, and pages
//! with the text of each file.

use std::fmt::Write as _;
use std::path::Path;
use std::{fs, io};

use rtc_content::escaped;

use super::coverage::{BranchCount, FileCoverage, Share, total};

/// Where it goes, in the folder of the project.
pub const FOLDER: &str = ".rt/coverage";
const LCOV: &str = "lcov.info";
const INDEX: &str = "index.html";
const STYLE: &str = "style.css";
/// What each share is of.
const PARTS: [&str; 3] = ["lines", "functions", "branches"];
const CSS: &str = include_str!("coverage.css");

/// Writes the whole report in `folder`.
///
/// # Errors
///
/// A file that cannot be written.
pub fn write(folder: &Path, files: &[FileCoverage]) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    fs::write(folder.join(LCOV), lcov(files))?;
    fs::write(folder.join(STYLE), CSS)?;
    fs::write(folder.join(INDEX), index(files))?;
    files.iter().try_for_each(|file| fs::write(folder.join(page_of(&file.path)), page(file)))
}

/// What the terminal shows: a line for each file, and the total.
#[must_use]
pub fn text(files: &[FileCoverage]) -> String {
    let all = ("all", total(files));
    let rows: Vec<_> = files.iter().map(|file| (file.path.as_str(), file.shares())).chain([all]).collect();
    let width = rows.iter().map(|(name, _)| name.chars().count()).max().unwrap_or(0);
    let [lines, functions, branches] = PARTS;
    let mut out = format!("\n{:width$}  {lines:>9}  {functions:>9}  {branches:>9}\n", "coverage");
    for (name, shares) in rows {
        let [lines, functions, branches] = shares.map(|share| share.percent() + " %");
        // Writing to a string cannot fail.
        let _ = writeln!(out, "{name:width$}  {lines:>9}  {functions:>9}  {branches:>9}");
    }
    let _ = writeln!(out, "the pages are in {FOLDER}/{INDEX}");
    out
}

/// The report in the format of LCOV, as `geninfo` describes it.
#[must_use]
pub fn lcov(files: &[FileCoverage]) -> String {
    let mut out = String::new();
    for file in files {
        let _ = writeln!(out, "TN:\nSF:{}", file.path);
        for function in &file.functions {
            // The name of a function tells it apart in a file, and several may have none.
            let _ = writeln!(out, "FN:{0},{1}:{0}", function.line, function.name);
        }
        for function in &file.functions {
            let _ = writeln!(out, "FNDA:{},{}:{}", function.count, function.name, function.line);
        }
        let [lines, functions, branches] = file.shares();
        let _ = writeln!(out, "FNF:{}\nFNH:{}", functions.all, functions.ran);
        for (at, branch) in file.branches.iter().enumerate() {
            branch_lcov(&mut out, at, branch);
        }
        let _ = writeln!(out, "BRF:{}\nBRH:{}", branches.all, branches.ran);
        for (line, count) in &file.lines {
            let _ = writeln!(out, "DA:{line},{count}");
        }
        let _ = writeln!(out, "LF:{}\nLH:{}\nend_of_record", lines.all, lines.ran);
    }
    out
}

fn branch_lcov(out: &mut String, at: usize, branch: &BranchCount) {
    let is_reached = branch.ways.iter().any(|count| *count > 0);
    for (way, count) in branch.ways.iter().enumerate() {
        let count = if is_reached { count.to_string() } else { "-".to_owned() };
        let _ = writeln!(out, "BRDA:{},{at},{way},{count}", branch.line);
    }
}

/// The name of the page of a file, which no other one has: a `-` of the path is written twice.
fn page_of(path: &str) -> String {
    format!("{}.html", path.replace('-', "--").replace('/', "-"))
}

fn whole(title: &str, main: &str) -> String {
    let title = escaped(title);
    format!(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" \
         content=\"width=device-width\">\n<title>{title}</title>\n<link rel=\"stylesheet\" href=\"{STYLE}\">\n</head>\n\
         <body>\n<main>\n{main}</main>\n</body>\n</html>\n"
    )
}

/// A figure for each part.
fn figures(shares: [Share; 3]) -> String {
    let figure = |(part, share): (&str, Share)| {
        let Share { ran, all } = share;
        format!("<div><dt>{}</dt><dd>{} %</dd><dd>{ran} of {all}</dd></div>\n", titled(part), share.percent())
    };
    format!("<dl>\n{}</dl>\n", PARTS.into_iter().zip(shares).map(figure).collect::<String>())
}

fn titled(word: &str) -> String {
    word.char_indices().map(|(at, c)| if at == 0 { c.to_ascii_uppercase() } else { c }).collect()
}

fn index(files: &[FileCoverage]) -> String {
    let heads = PARTS.map(|part| format!("<th scope=\"col\">{}</th>", titled(part))).concat();
    let mut main = format!("<h1>Coverage</h1>\n{}", figures(total(files)));
    let _ = writeln!(main, "<div class=\"wide\">\n<table>\n<tr><th scope=\"col\">File</th>{heads}</tr>");
    for file in files {
        let cells: String = file.shares().map(|share| format!("<td>{} %</td>", share.percent())).concat();
        let (page, path) = (page_of(&file.path), escaped(&file.path));
        let _ = writeln!(main, "<tr><th scope=\"row\"><a href=\"{page}\">{path}</a></th>{cells}</tr>");
    }
    main.push_str("</table>\n</div>\n");
    whole("Coverage", &main)
}

fn page(file: &FileCoverage) -> String {
    let path = escaped(&file.path);
    let mut main = format!("<p><a href=\"{INDEX}\">All the files</a></p>\n<h1>{path}</h1>\n{}", figures(file.shares()));
    main.push_str("<div class=\"wide\">\n<table class=\"code\">\n");
    for (number, line) in (1..).zip(file.text.lines()) {
        let count = file.lines.get(&number);
        let notes = notes(file, number);
        let class = match count {
            Some(0) => " class=\"no\"",
            _ if !notes.is_empty() => " class=\"part\"",
            _ => "",
        };
        let times = count.map(|count| format!("{count}×")).unwrap_or_default();
        let _ = writeln!(
            main,
            "<tr{class}><td>{number}</td><td>{times}</td><td><code>{}</code>{notes}</td></tr>",
            escaped(line)
        );
    }
    main.push_str("</table>\n</div>\n");
    whole(&file.path, &main)
}

/// What did not run of the functions and of the branches that start at a line.
fn notes(file: &FileCoverage, line: u32) -> String {
    let functions = file.functions.iter().filter(|function| function.line == line && function.count == 0);
    let functions = functions.map(|function| format!("{} is never called", function.name));
    let branches = file.branches.iter().filter(|branch| branch.line == line).flat_map(|branch| {
        let missing = branch.ways.iter().enumerate().filter(|(_, count)| **count == 0);
        missing.map(|(way, _)| format!("way {} of {} never runs", way + 1, branch.ways.len()))
    });
    functions.chain(branches).map(|note| format!("<small>{}</small>", escaped(&note))).collect::<Vec<_>>().concat()
}

#[cfg(test)]
mod tests {
    use super::super::coverage::tests::example;
    use super::{index, lcov, page, page_of, text};

    #[test]
    fn lcov_has_the_functions_the_branches_and_the_lines() {
        let expected = "TN:\nSF:src/size.ts\nFN:1,size:1\nFN:6,unused:6\nFNDA:3,size:1\nFNDA:0,unused:6\nFNF:2\nFNH:1\n\
                        BRDA:2,0,0,1\nBRDA:2,0,1,0\nBRDA:3,1,0,2\nBRDA:3,1,1,0\nBRF:4\nBRH:2\nDA:2,3\nDA:3,2\nDA:6,0\n\
                        LF:3\nLH:2\nend_of_record\n";
        assert_eq!(lcov(&[example()]), expected);
    }

    #[test]
    fn the_terminal_shows_each_file_and_the_total() {
        let shown = text(&[example()]);
        let rows: Vec<Vec<&str>> = shown.lines().map(|line| line.split_whitespace().collect()).collect();
        assert_eq!(rows[1], ["coverage", "lines", "functions", "branches"]);
        assert_eq!(rows[2], ["src/size.ts", "66.6", "%", "50.0", "%", "50.0", "%"]);
        assert_eq!(rows[3], ["all", "66.6", "%", "50.0", "%", "50.0", "%"]);
    }

    #[test]
    fn a_page_marks_what_did_not_run() {
        let shown = page(&example());
        let code = "if (value &gt; 3) return &quot;large&quot;;";
        let part = format!("<tr class=\"part\"><td>2</td><td>3×</td><td><code>  {code}</code><small>way 2 of 2 never");
        assert!(shown.contains(&part), "{shown}");
        let never =
            "<tr class=\"no\"><td>6</td><td>0×</td><td><code>const unused = () =&gt; 1;</code><small>unused is never";
        assert!(shown.contains(never), "{shown}");
        assert!(shown.contains("<tr><td>4</td><td></td><td><code>}</code></td></tr>"), "{shown}");
        assert!(index(&[example()]).contains("<a href=\"src-size.ts.html\">src/size.ts</a>"));
    }

    #[test]
    fn two_files_do_not_share_a_page() {
        assert_ne!(page_of("src/a-b.ts"), page_of("src/a/b.ts"));
        assert_eq!(page_of("src/ui/a-b.tsx"), "src-ui-a--b.tsx.html");
    }
}
