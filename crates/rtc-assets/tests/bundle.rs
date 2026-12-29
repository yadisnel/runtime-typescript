//! A sheet with the ones it imports, and the addresses of the files that it names.

use rtc_assets::css::{Fault, Wrong, bundled, print, texts};

type Files = [(&'static str, &'static str)];

fn reader(files: &'static Files) -> impl Fn(&str) -> Option<Vec<u8>> {
    |path| files.iter().find(|(name, _)| *name == path).map(|(_, text)| text.as_bytes().to_vec())
}

/// The text of `src/a.css` with the ones it imports; each file is served by its path under `/_a/`.
fn made(files: &'static Files) -> Result<String, Vec<Wrong>> {
    let read = reader(files);
    let texts = texts("src/a.css", &read)?;
    let sheet = bundled("src/a.css", &texts, &|path| read(path).map(|_| format!("/_a/{path}")))?;
    Ok(print(&sheet))
}

/// Each problem as `file: fault: message [text]`.
fn wrongs(files: &'static Files) -> Vec<String> {
    let told = |one: Wrong| {
        let text = files.iter().find(|(name, _)| *name == one.file).map_or("", |(_, text)| *text);
        let at = text.get(one.problem.start..one.problem.end).unwrap_or_default();
        format!("{}: {:?}: {} [{at}]", one.file, one.fault, one.problem.message)
    };
    made(files).expect_err("problems").into_iter().map(told).collect()
}

#[test]
fn an_imported_sheet_goes_in_the_place_of_its_import() {
    let files: &Files = &[
        ("src/a.css", "@charset \"utf-8\"; @import \"./b.css\"; @import url(../c/c.css); a { color: red }"),
        ("src/b.css", "@import \"../c/d.css\"; b { background: url('img/x.png') }"),
        ("src/img/x.png", ""),
        ("c/c.css", "c { background: url(../src/img/x.png) }"),
        ("c/d.css", "\u{feff}d { top: 0 }"),
    ];
    let expected = "d{top:0}b{background:url(\"/_a/src/img/x.png\")}c{background:url(/_a/src/img/x.png)}a{color:red}";
    assert!(made(files).expect("a sheet").ends_with(expected), "{:?}", made(files));
}

#[test]
fn what_an_import_asks_for_goes_around_its_rules() {
    let files: &Files = &[
        (
            "src/a.css",
            "@layer base, top; @import 'b.css' layer(base.x) supports((display: grid) and (not (top: 0))) screen and \
             (min-width: 9px); @import 'b.css' layer; @import 'b.css' supports(display: flex); @import 'b.css' print;",
        ),
        ("src/b.css", "b { top: 0 }"),
    ];
    assert_eq!(
        made(files).as_deref(),
        Ok("@layer base,top;@media screen and (min-width:9px){@supports ((display:grid) and (not (top:0)))\
            {@layer base.x{b{top:0}}}}@layer{b{top:0}}@supports (display:flex){b{top:0}}@media print{b{top:0}}")
    );
}

#[test]
fn two_sheets_that_import_each_other_have_their_rules_once() {
    let files: &Files =
        &[("src/a.css", "@import 'b.css'; a { top: 0 }"), ("src/b.css", "@import 'a.css'; b { top: 0 }")];
    assert_eq!(made(files).as_deref(), Ok("b{top:0}a{top:0}"));
}

#[test]
fn an_address_keeps_what_comes_after_the_file() {
    let files: &Files = &[
        ("src/a.css", "a { src: url(i.svg#x), url('i.svg?a#b'), url(/plain.svg), url(#c), url(data:x) }"),
        ("src/i.svg", ""),
    ];
    let expected = "a{src:url(/_a/src/i.svg#x),url(\"/_a/src/i.svg?a#b\"),url(/plain.svg),url(#c),url(data:x)}";
    assert_eq!(made(files).as_deref(), Ok(expected));
}

#[test]
fn each_problem_says_its_sheet_and_its_place() {
    let imports: &Files = &[
        ("src/a.css", "@import 'b.css'; @import 'c.css'; @import 'https://x.test/y.css';"),
        ("src/b.css", "a { top 0 }"),
    ];
    assert_eq!(
        wrongs(imports),
        [
            "src/a.css: Missing: There is no file `src/c.css` ['c.css']",
            "src/a.css: Remote: `https://x.test/y.css` is in another site; copy the sheet into the project \
             ['https://x.test/y.css']",
            "src/b.css: Css: This is neither a declaration nor a rule [top]",
        ]
    );
    let late: &Files = &[("src/a.css", "a { b: url(no.png) } @import 'b.css';"), ("src/b.css", "")];
    assert_eq!(
        wrongs(late),
        [
            "src/a.css: Missing: There is no file `src/no.png` [url(no.png)]",
            "src/a.css: Css: An `@import` goes before the other rules [@import]",
        ]
    );
    let out: &Files = &[("src/a.css", "@import '../../b.css';")];
    assert_eq!(wrongs(out), ["src/a.css: Missing: `../../b.css` leads out of the project ['../../b.css']"]);
    let out: &Files = &[("src/a.css", "a { b: url(../../c.png) }")];
    assert_eq!(wrongs(out), ["src/a.css: Missing: `../../c.png` leads out of the project [url(../../c.png)]"]);
    let read = |_: &str| Some(b"a\xff".to_vec());
    let found = texts("a.css", &read).expect_err("no text");
    assert_eq!((found[0].fault, found[0].problem.start), (Fault::Css, 1));
}
