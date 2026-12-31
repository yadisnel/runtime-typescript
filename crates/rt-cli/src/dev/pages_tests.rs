use std::path::PathBuf;

use rt_project::assets::Style;
use rt_project::hot::{Islands, Place};

use super::{Moved, Pages};

/// Pages with style sheets, each with its path, its address and its module.
fn styled(sheets: &[(&str, &str, &str)]) -> Pages {
    let style = |address: &str, module: &str| Style { address: address.to_owned(), module: module.to_owned() };
    let styles = sheets.iter().map(|(path, address, module)| ((*path).to_owned(), style(address, module))).collect();
    Pages { styles, islands: Islands::default() }
}

/// Pages with islands, each with its export, its address and what the server gives it.
fn with_islands(runtime: &str, islands: &[(&str, &str, &str)]) -> Pages {
    let place = |address: &str, given: &str| Place { address: address.to_owned(), given: given.to_owned() };
    let named = |name: &str| ("src/a.tsx".to_owned(), name.to_owned());
    let islands = Islands {
        runtime: runtime.to_owned(),
        places: islands.iter().map(|(name, address, given)| (named(name), place(address, given))).collect(),
        files: paths(&["/p/src/a.tsx", "/p/src/part.ts"]).into_iter().collect(),
    };
    Pages { islands, ..Pages::default() }
}

fn paths(paths: &[&str]) -> Vec<PathBuf> {
    paths.iter().map(PathBuf::from).collect()
}

fn step(old: &str, new: &str) -> Vec<(String, String)> {
    vec![(old.to_owned(), new.to_owned())]
}

#[test]
fn only_the_text_of_a_style_sheet_leaves_the_pages_as_they_are() {
    let before = styled(&[("a.css", "a1", ""), ("b.module.css", "b1", "x")]);
    let after = styled(&[("a.css", "a2", ""), ("b.module.css", "b1", "x")]);
    let moved = Some(Moved { styles: step("a1", "a2"), ..Moved::default() });
    assert_eq!(before.moved(&after, &paths(&["/p/a.css"])), moved);
    assert_eq!(before.moved(&after, &paths(&["/p/a.css", "/p/part.CSS"])), moved);
    // The program may be another one too.
    assert_eq!(before.moved(&after, &paths(&["/p/a.css", "/p/main.ts"])), None);
    // The program has the address of any other file.
    assert_eq!(before.moved(&after, &paths(&["/p/a.css", "/p/logo.png"])), None);
    // The pages have the names of the classes.
    let renamed = styled(&[("a.css", "a1", ""), ("b.module.css", "b2", "y")]);
    assert_eq!(before.moved(&renamed, &paths(&["/p/b.module.css"])), None);
    let fewer = styled(&[("a.css", "a2", "")]);
    assert_eq!(before.moved(&fewer, &paths(&["/p/a.css"])), None);
    assert_eq!(before.moved(&before, &paths(&["/p/a.css"])), None);
}

#[test]
fn the_code_of_an_island_changes_alone_when_the_server_gives_it_the_same() {
    let before = with_islands("rt1", &[("A", "a1#A", "{ }"), ("B", "b1#B", "")]);
    let after = with_islands("rt1", &[("A", "a2#A", "{ }"), ("B", "b1#B", "")]);
    let moved = Some(Moved { islands: step("a1#A", "a2#A"), ..Moved::default() });
    assert_eq!(before.moved(&after, &paths(&["/p/src/a.tsx"])), moved);
    assert_eq!(before.moved(&after, &paths(&["/p/src/a.tsx", "/p/src/part.ts"])), moved);
    let of_server = paths(&["/p/src/a.tsx", "/p/src/page.tsx"]);
    assert_eq!(before.moved(&after, &of_server), None, "a page of the server changed too");
    for (other, why) in [
        (with_islands("rt2", &[("A", "a2#A", "{ }"), ("B", "b1#B", "")]), "another runtime"),
        (with_islands("rt1", &[("A", "a2#A", "{ size: number; }"), ("B", "b1#B", "")]), "other props"),
        (with_islands("rt1", &[("A", "a2#A", "{ }")]), "an island less"),
        (before.clone(), "nothing for the browser"),
    ] {
        assert_eq!(before.moved(&other, &paths(&["/p/src/a.tsx"])), None, "{why}");
    }
}

#[test]
fn a_change_of_an_island_goes_with_that_of_a_style_sheet() {
    let both = |address: &str, sheet: &str| Pages {
        styles: styled(&[("a.css", sheet, "")]).styles,
        ..with_islands("rt1", &[("A", address, "")])
    };
    let moved = Moved { styles: step("s1", "s2"), islands: step("a1#A", "a2#A") };
    let changed = paths(&["/p/src/a.tsx", "/p/a.css"]);
    assert_eq!(both("a1#A", "s1").moved(&both("a2#A", "s2"), &changed), Some(moved));
}
