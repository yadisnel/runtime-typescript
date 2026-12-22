//! The options of the link and the build id (FR-003, FR-010).

mod common;

use std::path::{Path, PathBuf};

use common::Folder;
use rt_names::{LINUX_ARM64, LINUX_X64};
use rtc_link::inputs::{Input, Kind, Libc, Reason};
use rtc_link::link::{BUILD_ID_LEN, arguments, build_id};

fn input(path: PathBuf, kind: Kind) -> Input {
    Input { path, kind, reason: Reason::Application }
}

fn words(libc: Libc) -> String {
    let inputs = [input("a.o".into(), Kind::Object)];
    let words = arguments(LINUX_ARM64, libc, &inputs, [0xab; BUILD_ID_LEN], Path::new("dist/app"));
    words.iter().map(|word| word.to_str().expect("text")).collect::<Vec<_>>().join(" ")
}

#[test]
fn the_command_of_the_contract() {
    let contract = include_str!("../../../specs/013-linking-and-binary/contracts/link-command.md");
    let blocks: Vec<&str> = contract.split("```text\n").skip(1).filter_map(|rest| rest.split("\n```").next()).collect();
    let id = "ab".repeat(BUILD_ID_LEN);
    for (block, libc) in blocks[..2].iter().zip([Libc::Musl, Libc::Gnu]) {
        let (options, _) = block.split_once(" <inputs>").expect("the contract ends with the inputs");
        let options = options.split_whitespace().skip(1).collect::<Vec<_>>().join(" ");
        let options = options
            .replace("<build id>", &id)
            .replace("dist/<name>", "dist/app")
            .replace("<loader>", "/lib/ld-linux-aarch64.so.1");
        assert_eq!(words(libc), format!("{options} a.o"));
    }
}

#[test]
fn the_build_id_depends_on_what_the_files_say_and_not_on_where_they_are() {
    let folder = Folder::new("link-id");
    let here = [input(folder.write("here/a.o", b"code"), Kind::Object)];
    let there = [input(folder.write("there/b.o", b"code"), Kind::Object)];
    let id =
        |target, libc, inputs: &[Input], sections: &[&[u8]]| build_id(target, libc, inputs, sections).expect("files");
    let base = id(LINUX_X64, Libc::Musl, &here, &[b"assets"]);
    assert_eq!(base, id(LINUX_X64, Libc::Musl, &there, &[b"assets"]));

    let other = [input(folder.write("other/a.o", b"other"), Kind::Object)];
    let twice = [here[0].clone(), here[0].clone()];
    let gnu = id(LINUX_X64, Libc::Gnu, &here, &[b"assets"]);
    assert_ne!(gnu, id(LINUX_ARM64, Libc::Gnu, &here, &[b"assets"]), "the loader changes");
    let mut different = vec![
        gnu,
        id(LINUX_X64, Libc::Musl, &other, &[b"assets"]),
        id(LINUX_X64, Libc::Musl, &twice, &[b"assets"]),
        id(LINUX_X64, Libc::Musl, &here, &[b"pages"]),
    ];
    different.extend(
        [Kind::Archive, Kind::Crt, Kind::Shared]
            .map(|kind| id(LINUX_X64, Libc::Musl, &[input(here[0].path.clone(), kind)], &[b"assets"])),
    );
    for (at, one) in different.iter().enumerate() {
        assert_ne!(*one, base);
        assert!(!different[..at].contains(one), "{at}");
    }
}

#[test]
fn an_input_that_cannot_be_read_is_named() {
    let folder = Folder::new("link-missing");
    let path = folder.path().join("missing.o");
    let error = build_id(LINUX_X64, Libc::Musl, &[input(path.clone(), Kind::Object)], &[]).expect_err("no file");
    assert!(error.to_string().starts_with(&format!("{}: ", path.display())), "{error}");
}
