//! The options of the link, the build id and the link itself (FR-001, FR-003, FR-010).

mod common;
#[path = "common/image.rs"]
mod image;
#[path = "common/program.rs"]
mod program;

use std::path::Path;

use common::Folder;
use image::{manifest, section};
use program::{greeting, input, inputs};
use rt_link::Debug;
use rt_names::{LINUX_ARM64, LINUX_X64, Target};
use rtc_diag::Code;
use rtc_link::inputs::{Input, Kind, Libc, Reason, SECTIONS};
use rtc_link::link::{BUILD_ID_LEN, BuildId, Link};
use rtc_link::manifest::Manifest;
use rtc_link::sections::Sections;

const PARTS: Sections<'static> = Sections {
    assets: b"assets",
    pages: b"",
    routes: b"routes",
    functions: b"",
    locales: b"locales",
    zones: b"zones",
    sbom: "{}",
    licenses: "MIT",
};

fn id(inputs: &[Input], manifest: &Manifest, sections: Sections<'_>) -> BuildId {
    Link::read(inputs.to_vec(), manifest, sections).expect("files").build_id()
}

#[test]
fn the_command_of_the_contract() {
    let contract = include_str!("../../../specs/013-linking-and-binary/contracts/link-command.md");
    let blocks: Vec<&str> = contract.split("```text\n").skip(1).filter_map(|rest| rest.split("\n```").next()).collect();
    for (block, libc) in blocks[..2].iter().zip([Libc::Musl, Libc::Gnu]) {
        let manifest = manifest(LINUX_ARM64, libc);
        let inputs = vec![input(SECTIONS.into(), Reason::Sections)];
        let link = Link::read(inputs, &manifest, PARTS).expect("nothing to read");
        let words = link.arguments(Path::new("dist/app"));
        let words: Vec<&str> = words.iter().map(|word| word.to_str().expect("text")).collect();
        let id: String = link.build_id().iter().map(|byte| format!("{byte:02x}")).collect::<Vec<_>>().concat();
        let (options, _) = block.split_once(" <inputs>").expect("the contract ends with the inputs");
        let options = options.split_whitespace().skip(1).collect::<Vec<_>>().join(" ");
        let options = options
            .replace("<build id>", &id)
            .replace("dist/<name>", "dist/app")
            .replace("<loader>", "/lib/ld-linux-aarch64.so.1");
        assert_eq!(words.join(" "), format!("{options} {SECTIONS}"));
    }
}

#[test]
fn the_build_id_depends_on_what_the_files_say_and_not_on_where_they_are() {
    let folder = Folder::new("link-id");
    let here = [input(folder.write("here/a.o", b"code"), Reason::Application)];
    let there = [input(folder.write("there/b.o", b"code"), Reason::Application)];
    let musl = manifest(LINUX_X64, Libc::Musl);
    let base = id(&here, &musl, PARTS);
    assert_eq!(base, id(&there, &musl, PARTS));

    let other = [input(folder.write("other/a.o", b"other"), Reason::Application)];
    let twice = [here[0].clone(), here[0].clone()];
    let mut different = vec![
        id(&here, &manifest(LINUX_X64, Libc::Gnu), PARTS),
        id(&here, &manifest(LINUX_ARM64, Libc::Gnu), PARTS),
        id(&here, &Manifest { version: "1.2.1".to_owned(), ..musl.clone() }, PARTS),
        id(&other, &musl, PARTS),
        id(&twice, &musl, PARTS),
        id(&here, &musl, Sections { assets: b"", pages: b"assets", ..PARTS }),
        id(&here, &musl, Sections { sbom: "{ }", ..PARTS }),
    ];
    different.extend(
        [Kind::Archive, Kind::Crt, Kind::Shared].map(|kind| id(&[Input { kind, ..here[0].clone() }], &musl, PARTS)),
    );
    for (at, one) in different.iter().enumerate() {
        assert_ne!(*one, base, "{at}");
        assert!(!different[..at].contains(one), "{at}");
    }
}

#[test]
fn an_input_that_cannot_be_read_is_named() {
    let folder = Folder::new("link-missing");
    let path = folder.path().join("missing.o");
    let manifest = manifest(LINUX_X64, Libc::Musl);
    let error = Link::read(vec![input(path.clone(), Reason::Application)], &manifest, PARTS).expect_err("no file");
    assert!(error.to_string().starts_with(&format!("{}: ", path.display())), "{error}");
}

/// The three texts of `.rt_manifest`, read as `contracts/sections.md` says.
fn texts(section: &[u8]) -> [&str; 3] {
    let number = |at: usize| {
        let bytes = section[at..at + 8].try_into().expect("8 bytes");
        usize::try_from(u64::from_le_bytes(bytes)).expect("a place")
    };
    assert_eq!(section[..8], *b"RTMF\x01\0\0\0");
    [8, 24, 40].map(|at| {
        let (start, len) = (number(at), number(at + 8));
        std::str::from_utf8(&section[start..start + len]).expect("text")
    })
}

fn check(name: &str, target: Target, libc: Libc) {
    let folder = Folder::new(name);
    let manifest = manifest(target, libc);
    let link = Link::read(inputs(&folder, target), &manifest, PARTS).expect("files");
    let linked = link.run(Debug::Keep).expect("a program");
    let find = |name: &str| section(&linked.executable, name);
    assert_eq!(linked.manifest, manifest.json(link.build_id()));
    assert_eq!(texts(&find(".rt_manifest").expect("a manifest")), [&*linked.manifest, "{}", "MIT"]);
    assert_eq!(find(".rt_assets").as_deref(), Some(&b"assets"[..]));
    assert_eq!(find(".rt_routes").as_deref(), Some(&b"routes"[..]));
    assert_eq!((find(".rt_pages"), find(".rt_fn")), (None, None));
    assert_eq!(find(".rt_lines").as_deref(), Some(&b".rt_lines"[..]));
    let note = find(".note.gnu.build-id").expect("a note");
    assert_eq!(note[note.len() - BUILD_ID_LEN..], link.build_id());
    let interpreter = find(".interp");
    assert_eq!(interpreter.is_some(), libc == Libc::Gnu);
    assert_eq!(linked.executable, link.run(Debug::Keep).expect("a program").executable, "the same bytes again");
}

#[test]
fn programs_for_both_targets_and_both_c_libraries() {
    check("link-x64", LINUX_X64, Libc::Musl);
    check("link-arm64", LINUX_ARM64, Libc::Musl);
    check("link-gnu", LINUX_X64, Libc::Gnu);
}

#[test]
fn each_problem_of_the_link_is_an_error() {
    let folder = Folder::new("link-errors");
    let manifest = manifest(LINUX_X64, Libc::Musl);
    let mut without = inputs(&folder, LINUX_X64);
    without.remove(1);
    let errors = Link::read(without, &manifest, PARTS).expect("files").run(Debug::Keep).expect_err("no greeting");
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].code, Code::BuildLink.name());
    assert!(errors[0].message.contains("greeting") && errors[0].message.contains("start.o"), "{errors:?}");

    let mut other = inputs(&folder, LINUX_X64);
    other[1] = input(folder.write("arm.o", &greeting(LINUX_ARM64, "hello")), Reason::Ffi);
    let errors = Link::read(other, &manifest, PARTS).expect("files").run(Debug::Keep).expect_err("another machine");
    assert!(errors[0].message.contains("arm.o"), "{errors:?}");
}
