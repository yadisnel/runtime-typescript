//! The generator: from the pinned files it builds the files of `rt-cldr` byte for byte, and data that does not read and
//! wrong arguments are errors that say where.

mod support;

use std::collections::BTreeMap;
use std::process::Command;

use rt_cldrgen::source::Source as _;
use rt_cldrgen::{OUTPUT, collation, generate, pinned, pinned_file, run, write};
use support::repo;

#[test]
fn the_pinned_files_give_the_committed_ones() {
    let [ucd, icu, cldr] =
        ["ucd", "cldr", "cldr-common"].map(|name| pinned(&repo(), name).unwrap());
    let idna = pinned_file(&repo(), "idna-mapping").unwrap();
    let files = generate((&ucd, &idna), &icu, &cldr).unwrap();
    let said = write(&repo().join(OUTPUT), &files, true).unwrap();
    let names = [
        "data/collation-root.bin",
        "data/collation-locales.bin",
        "data/bundles.bin",
        "src/tables.rs",
        "src/idna_tables.rs",
        "src/layout_tables.rs",
        "src/script_tables.rs",
    ];
    assert_eq!(said, names.map(|name| format!("{name} is up to date")));
}

#[test]
fn files_are_written_and_compared() {
    let dir = std::env::temp_dir().join(format!("rt-cldrgen-write-{}", std::process::id()));
    let files = [("a.bin", b"one".to_vec())];
    assert!(
        write(&dir, &files, false).unwrap_err().contains("a.bin: "),
        "the folder does not exist"
    );
    std::fs::create_dir_all(&dir).unwrap();
    assert!(
        write(&dir, &files, true)
            .unwrap_err()
            .starts_with("a.bin is not what the generator writes")
    );
    assert_eq!(write(&dir, &files, false).unwrap(), ["a.bin, 3 bytes"]);
    assert_eq!(write(&dir, &files, true).unwrap(), ["a.bin is up to date"]);
    assert!(write(&dir, &[("a.bin", b"two".to_vec())], true).is_err());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn data_that_does_not_read_is_an_error() {
    let mut ucd: BTreeMap<String, String> = BTreeMap::new();
    let mut icu: BTreeMap<String, String> = BTreeMap::new();
    assert_eq!(
        generate((&ucd, &BTreeMap::new()), &icu, &BTreeMap::new()).unwrap_err(),
        "no file UnicodeData.txt"
    );
    ucd.insert("UnicodeData.txt".into(), String::new());
    icu.insert("data/unidata/FractionalUCA.txt".into(), "0041; [29, 05, 05\n".into());
    assert!(collation::root(&ucd, &icu).unwrap_err().contains("FractionalUCA.txt:1"));
}

#[test]
fn a_tailoring_that_does_not_build_is_an_error() {
    let all = pinned(&repo(), "cldr").unwrap();
    let (ucd, root) = (pinned(&repo(), "ucd").unwrap(), "data/coll/root.txt");
    for (rules, error) in
        [("&", "aa standard: "), ("[reorder Grek Grek]", "aa standard: [reorder]")]
    {
        let mut icu = BTreeMap::from([(root.to_owned(), all.read(root).unwrap())]);
        let uca = "data/unidata/FractionalUCA.txt";
        icu.insert(uca.into(), all.read(uca).unwrap());
        let bundle = format!("aa{{ collations{{ standard{{ Sequence{{\"{rules}\"}} }} }} }}");
        icu.insert("data/coll/aa.txt".into(), bundle);
        let e = generate((&ucd, &BTreeMap::new()), &icu, &BTreeMap::new()).unwrap_err();
        assert!(e.starts_with(error), "{e}");
    }
}

#[test]
fn wrong_arguments_and_unknown_archives_are_errors() {
    assert_eq!(run(&["--force".into()], &repo()), Err("usage: rt-cldrgen [--check]".into()));
    assert!(pinned(&repo(), "no-such-archive").unwrap_err().contains("no pinned row"));
    let out = Command::new(env!("CARGO_BIN_EXE_rt-cldrgen")).arg("--nope").output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(String::from_utf8_lossy(&out.stderr), "rt-cldrgen: usage: rt-cldrgen [--check]\n");
}

#[test]
fn the_program_says_that_the_files_are_up_to_date() {
    let out = Command::new(env!("CARGO_BIN_EXE_rt-cldrgen")).arg("--check").output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(String::from_utf8_lossy(&out.stdout).ends_with("is up to date\n"));
}
