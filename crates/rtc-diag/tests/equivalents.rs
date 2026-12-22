//! The table of equivalents and its search (016 FR-012).

use std::collections::BTreeSet;

use rtc_diag::equivalents::{Equivalent, all, find, render, unknown};

/// The rows SC-004 asks for.
const ROWS: usize = 300;

fn constructs(api: &str) -> Vec<&'static str> {
    find(api).into_iter().map(|row| row.rt).collect()
}

#[test]
fn the_table_has_its_rows_and_no_name_twice() {
    assert!(all().len() >= ROWS, "{} rows", all().len());
    let names: Vec<&str> = all().iter().flat_map(|row| row.from.iter().copied()).collect();
    assert_eq!(names.iter().collect::<BTreeSet<_>>().len(), names.len());
}

#[test]
fn a_name_is_found_whole_first() {
    assert_eq!(constructs("useState"), ["`signal` of `rt:ui`"]);
    assert_eq!(constructs(" useState() "), ["`signal` of `rt:ui`"]);
    assert_eq!(constructs("USESTATE"), ["`signal` of `rt:ui`"]);
    assert_eq!(constructs("express.Router"), ["`router` of `rt:http`"]);
}

#[test]
fn a_star_is_any_name() {
    assert_eq!(constructs("prisma.user.findMany"), constructs("prisma.*.findMany"));
    assert_eq!(constructs("prisma.user.findMany").len(), 1);
    assert_eq!(constructs("prisma.findMany"), Vec::<&str>::new());
}

#[test]
fn the_end_of_a_name_finds_every_row_that_has_it() {
    let frameworks: Vec<&str> = find("findMany").into_iter().map(|row| row.framework).collect();
    assert_eq!(frameworks, ["Prisma", "Drizzle"]);
    assert_eq!(constructs("tate"), Vec::<&str>::new());
    assert_eq!(constructs(""), Vec::<&str>::new());
}

#[test]
fn a_name_that_is_not_there_has_the_nearest() {
    assert!(unknown("useStat").starts_with("there is no equivalence for `useStat`; the nearest: `useState`"));
    assert_eq!(unknown("nothing-like-it"), "there is no equivalence for `nothing-like-it`");
}

#[test]
fn a_row_is_printed_with_its_example_indented() {
    let row =
        Equivalent { from: &["a", "b.a"], framework: "B", rt: "`c`", notes: "Use it.", example: "c();\n\nc();\n" };
    assert_eq!(render(&row), "a, b.a (B)\n\nIn rt: `c`\n\nUse it.\n\n  c();\n\n  c();\n");
}
