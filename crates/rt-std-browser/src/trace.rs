//! The trace of a page of a test that failed: what the test did, what the page asked the network and wrote in
//! its console, and its screenshots, in one page of HTML that needs no program to open.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::{fs, io};

use rt_json_core::{Value, to_string};

const STYLE: &str = "body{font:14px/1.5 system-ui,sans-serif;margin:2rem auto;max-width:72rem;padding:0 1rem;color:#1a1a1a;\
                     background:#fff}h1{font-size:1.4rem}h2{font-size:1rem;margin-top:2rem}table{border-collapse:collapse;\
                     width:100%}td,th{border-top:1px solid #ddd;padding:.3rem .6rem;text-align:left;vertical-align:top}\
                     td{overflow-wrap:anywhere}td:first-child{white-space:nowrap;font-variant-numeric:tabular-nums}\
                     .wrong{color:#b3261e}img{border:1px solid #ddd;max-width:100%}\
                     @media(prefers-color-scheme:dark){body{color:#eee;background:#161616}td,th,img{border-color:#444}\
                     .wrong{color:#ff8a80}}";

/// The most bytes of a name in that of a file, which a system of files lets have 255 with all its parts.
const LONGEST: usize = 80;

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// A name for a folder or a file, from that of a test or a screenshot. One that loses more than its spaces and the marks
/// between its groups, or that is too long, ends with a number of its own, so that two names have two files.
#[must_use]
pub fn file_name(name: &str) -> String {
    let plain = name.chars().map(|letter| if letter.is_alphanumeric() { letter } else { '-' }).collect::<String>();
    let words: Vec<&str> = plain.split('-').filter(|word| !word.is_empty()).collect();
    let mut short = words.join("-");
    let is_whole = name.chars().all(|letter| letter.is_alphanumeric() || letter == ' ' || letter == '>');
    if is_whole && short.len() <= LONGEST && !short.is_empty() {
        return short;
    }
    short.truncate(short.floor_char_boundary(LONGEST));
    // FNV-1a of 32 bits.
    let number = name.bytes().fold(0x811C_9DC5_u32, |hash, byte| (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193));
    format!("{short}-{number:08x}")
}

fn list<'v>(trace: &'v Value, name: &str) -> &'v [Value] {
    trace.get(name).and_then(Value::as_array).unwrap_or_default()
}

fn text<'v>(value: &'v Value, name: &str) -> &'v str {
    value.get(name).and_then(Value::as_str).unwrap_or_default()
}

fn number(value: &Value, name: &str) -> f64 {
    value.get(name).and_then(Value::as_f64).unwrap_or_default()
}

/// A part of the page: a table with a row for each thing, whose first column is its time.
fn table(out: &mut String, title: &str, heads: &[&str], rows: &[(f64, bool, Vec<String>)]) {
    // Writing to a string cannot fail.
    let _ = write!(out, "<h2>{title}</h2>\n<table>\n<tr><th>Time");
    for head in heads {
        let _ = write!(out, "<th>{head}");
    }
    for (at, is_wrong, cells) in rows {
        let _ = write!(out, "\n<tr{}><td>{at:.0} ms", if *is_wrong { " class=\"wrong\"" } else { "" });
        for cell in cells {
            let _ = write!(out, "<td>{}", escaped(cell));
        }
    }
    out.push_str("\n</table>\n");
}

/// The page of the trace of `test`.
#[must_use]
pub fn html(test: &str, trace: &Value) -> String {
    let title = escaped(test);
    let engine = escaped(text(trace, "engine"));
    let mut out = format!(
        "<!DOCTYPE html>\n<html lang=\"en\">\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width\">\n<title>{title}</title>\n<style>{STYLE}</style>\n\
         <h1>{title}</h1>\n<p>{engine}</p>\n"
    );
    let actions = list(trace, "actions").iter().map(|action| {
        let error = text(action, "error");
        let cells =
            vec![text(action, "name").to_owned(), format!("{:.0} ms", number(action, "took")), error.to_owned()];
        (number(action, "at"), !error.is_empty(), cells)
    });
    table(&mut out, "Actions", &["Action", "Took", "Error"], &actions.collect::<Vec<_>>());
    let network = list(trace, "network").iter().map(|request| {
        let status = number(request, "status");
        let shown = if status == 0.0 { "no answer".to_owned() } else { status.to_string() };
        let cells = vec![text(request, "method").to_owned(), text(request, "url").to_owned(), shown];
        (number(request, "at"), status == 0.0 || status >= 400.0, cells)
    });
    table(&mut out, "Network", &["Method", "Address", "Status"], &network.collect::<Vec<_>>());
    let console = list(trace, "console").iter().map(|line| {
        let level = text(line, "level");
        (number(line, "at"), level == "error", vec![level.to_owned(), text(line, "text").to_owned()])
    });
    table(&mut out, "Console", &["Level", "Text"], &console.collect::<Vec<_>>());
    out.push_str("<h2>Screenshots</h2>\n");
    for picture in list(trace, "screenshots") {
        let (at, image) = (number(picture, "at"), escaped(text(picture, "image")));
        let _ = writeln!(
            out,
            "<p>{at:.0} ms<br><img alt=\"The page at {at:.0} ms\" src=\"data:image/png;base64,{image}\">"
        );
    }
    out
}

/// The console of a page, one line for each thing.
#[must_use]
pub fn console(trace: &Value) -> String {
    list(trace, "console").iter().fold(String::new(), |mut out, line| {
        let _ = writeln!(out, "{:.0} ms {}: {}", number(line, "at"), text(line, "level"), text(line, "text"));
        out
    })
}

/// Writes the trace of `test` in `folder`: the page, the same in JSON, the console and the last screenshot, for which
/// `decoded` reads base 64. It gives their paths.
///
/// # Errors
///
/// Those of the disk.
pub fn write(
    folder: &Path,
    test: &str,
    trace: &Value,
    decoded: impl Fn(&str) -> Option<Vec<u8>>,
) -> io::Result<Vec<PathBuf>> {
    fs::create_dir_all(folder)?;
    let mut files = vec![
        ("trace.html", html(test, trace).into_bytes()),
        ("trace.json", to_string(trace).unwrap_or_default().into_bytes()),
        ("console.txt", console(trace).into_bytes()),
    ];
    if let Some(image) = list(trace, "screenshots").last().and_then(|picture| decoded(text(picture, "image"))) {
        files.push(("screenshot.png", image));
    }
    files
        .into_iter()
        .map(|(name, bytes)| {
            let path = folder.join(name);
            fs::write(&path, bytes).map(|()| path)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::{env, fs, process};

    use rt_json_core::parse;

    use super::{LONGEST, file_name, html, write};

    const TRACE: &str = r#"{
        "engine": "chromium",
        "actions": [
            {"at": 1, "name": "goto(\"/\")", "took": 30.4, "error": ""},
            {"at": 40, "name": "getByText(\"<b>\").click()", "took": 5, "error": "nothing in the page is that"}
        ],
        "network": [
            {"at": 2, "method": "GET", "url": "http://localhost:1/", "status": 200},
            {"at": 3, "method": "POST", "url": "http://localhost:1/a", "status": 0}
        ],
        "console": [{"at": 4, "level": "error", "text": "wrong & bad"}],
        "screenshots": [{"at": 9, "image": "QUJD"}]
    }"#;

    #[test]
    fn a_page_tells_what_happened() {
        let page = html("signs up > a name", &parse(TRACE.as_bytes()).expect("a trace"));
        for wanted in [
            "<title>signs up &gt; a name</title>",
            "<tr><td>1 ms<td>goto(&quot;/&quot;)<td>30 ms<td>",
            "<tr class=\"wrong\"><td>40 ms<td>getByText(&quot;&lt;b&gt;&quot;).click()<td>5 ms<td>nothing",
            "<tr><td>2 ms<td>GET<td>http://localhost:1/<td>200",
            "<tr class=\"wrong\"><td>3 ms<td>POST<td>http://localhost:1/a<td>no answer",
            "<tr class=\"wrong\"><td>4 ms<td>error<td>wrong &amp; bad",
            "src=\"data:image/png;base64,QUJD\"",
        ] {
            assert!(page.contains(wanted), "{wanted} is not in\n{page}");
        }
    }

    #[test]
    fn the_files_of_a_trace_are_in_its_folder() {
        let folder = env::temp_dir().join(format!("rt-trace-{}", process::id()));
        let trace = parse(TRACE.as_bytes()).expect("a trace");
        let decoded = |text: &str| (text == "QUJD").then(|| b"ABC".to_vec());
        let paths = write(&folder, "a", &trace, decoded).expect("written");
        let names: Vec<_> = paths.iter().filter_map(|path| path.file_name()?.to_str()).collect();
        assert_eq!(names, ["trace.html", "trace.json", "console.txt", "screenshot.png"]);
        assert_eq!(fs::read(&paths[3]).expect("the screenshot"), b"ABC");
        assert_eq!(fs::read_to_string(&paths[2]).expect("the console"), "4 ms error: wrong & bad\n");
        fs::remove_dir_all(folder).expect("removed");
    }

    #[test]
    fn a_name_is_one_for_a_file() {
        assert_eq!(file_name("the page > signs up"), "the-page-signs-up");
        assert_eq!(file_name(&"a".repeat(80)), "a".repeat(80));
        let signs = file_name("the page > signs up: ¿qué?");
        assert!(signs.starts_with("the-page-signs-up-qué-"), "{signs}");
    }

    /// Two tests with one file would be compared with the image of each other.
    #[test]
    fn two_names_have_two_files() {
        let long = "a group with a long name > and another one inside of it > a test with a long name too, ";
        let pairs = [
            ("a price < 10".to_owned(), "a price > 10".to_owned()),
            (format!("{long}one"), format!("{long}two")),
            ("?".to_owned(), "!".to_owned()),
            ("página".repeat(40), "página".repeat(41)),
        ];
        for (one, other) in pairs {
            let names = [file_name(&one), file_name(&other)];
            assert_ne!(names[0], names[1], "{one}");
            assert!(names.iter().all(|name| !name.is_empty() && name.len() <= LONGEST + 9), "{names:?}");
        }
    }
}
