//! Members of archives: only the ones that define something that is missing are linked.

use rt_link::{Input, Options};
use rt_object::elf;

use crate::fixture::{Unit, X86, archive, start, try_link};
use crate::image::Image;

/// A member with a function of one byte that calls others.
fn member(name: &str, code: u8, calls: &[&str]) -> Vec<u8> {
    let mut unit = Unit::new(X86);
    let mut bytes = vec![code; 4];
    bytes.resize(4 + 4 * calls.len(), 0);
    let text = unit.code(&format!(".text.{name}"), &bytes);
    unit.define(name, text, 0);
    for (call, offset) in calls.iter().zip((4..).step_by(4)) {
        let symbol = unit.undefined(call);
        unit.relocate(text, offset, symbol, elf::R_X86_64_PC32, -4);
    }
    unit.finish()
}

fn program(calls: &[&str]) -> Vec<u8> {
    let (mut unit, text) = start(X86, &vec![0; 4 * calls.len()]);
    for (call, offset) in calls.iter().zip((0..).step_by(4)) {
        let symbol = unit.undefined(call);
        unit.relocate(text, offset, symbol, elf::R_X86_64_PC32, -4);
    }
    unit.finish()
}

fn link(inputs: &[(&str, &[u8])]) -> Result<Image, String> {
    try_link(&Options::default(), inputs)
        .map(|output| Image::new(output.executable))
        .map_err(|error| error.to_string())
}

#[test]
fn members_that_are_needed() {
    let first = archive(&[
        ("one.o", &["one"], member("one", 1, &["three"])),
        ("two.o", &["two"], b"not read".to_vec()),
        ("four.o", &["four"], member("four", 4, &["one"])),
    ]);
    // The second archive has a member that the first one needs, and one that it needs from the first.
    let second = archive(&[
        ("three.o", &["three"], member("three", 3, &["four"])),
        ("one.o", &["one"], member("one", 9, &[])),
    ]);
    let program = program(&["one"]);
    let inputs = [
        ("a.o", &program[..]),
        ("first.a", &first),
        ("second.a", &second),
    ];
    let image = link(&inputs).expect("a link");
    for (name, code) in [("one", 1), ("three", 3), ("four", 4)] {
        assert_eq!(image.memory(image.symbol(name), 4), [code; 4]);
    }
    // The archives can go before the objects that need them.
    let image = link(&[inputs[1], inputs[2], inputs[0]]).expect("a link");
    assert_eq!(image.memory(image.symbol("one"), 4), [1; 4]);
}

/// The start of the program can be in an archive, and an empty archive has nothing.
#[test]
fn a_program_in_an_archive() {
    let library = archive(&[("start.o", &["_start"], program(&[]))]);
    let empty = archive(&[]);
    let image = link(&[("empty.a", &empty), ("a.a", &library)]).expect("a link");
    assert_eq!(image.entry(), image.address(".text"));
    assert!(link(&[("bare.a", b"!<arch>\n"), ("a.a", &library)]).is_ok());
}

/// A weak use does not bring a member.
#[test]
fn weak_uses() {
    let (mut unit, text) = start(X86, &[0; 8]);
    let weak = unit.weak("one");
    unit.relocate(text, 0, weak, elf::R_X86_64_64, 0);
    let library = archive(&[("one.o", &["one"], member("one", 1, &[]))]);
    let image = link(&[("a.o", &unit.finish()), ("one.a", &library)]).expect("a link");
    assert_eq!(image.try_symbol("one"), None);
    assert_eq!(image.long(image.entry()), 0);
}

/// Two archives that keep their symbols define the same one, and so does the program. Each one calls its own, sees what
/// it does not define, and shows only its exports.
#[test]
fn archives_that_keep_their_symbols() {
    let library = |export: &str, code: u8| {
        archive(&[
            ("a.o", &[export], member(export, code, &["same", "shared"])),
            ("b.o", &["same"], member("same", code + 1, &[])),
        ])
    };
    let (first, second) = (library("out_one", 1), library("out_two", 3));
    let program = program(&["out_one", "out_two", "same"]);
    let (own, shared) = (member("same", 9, &[]), member("shared", 8, &[]));
    let input = |name, data, exports| Input {
        name,
        data,
        exports,
    };
    let inputs = [
        input("a.o", &program[..], None),
        input("first.a", &first, Some("out_")),
        input("second.a", &second, Some("out_")),
        input("same.o", &own, None),
        input("shared.o", &shared, None),
    ];
    let output = rt_link::link(&Options::default(), &inputs).expect("a link");
    let image = Image::new(output.executable);
    // The code of the function that a call reaches: its place is relative to the end of the four bytes.
    let called = |from: u64, call: u64| {
        let place = from + 4 * call;
        let offset = image.memory(place, 4);
        let offset = i32::from_le_bytes(offset.try_into().expect("four bytes"));
        image.memory((place + 4).wrapping_add_signed(offset.into()), 1)[0]
    };
    let start = image.entry();
    assert_eq!([0, 1, 2].map(|call| called(start, call)), [1, 3, 9]);
    let (one, two) = (image.symbol("out_one"), image.symbol("out_two"));
    assert_eq!([1, 2].map(|call| called(one, call)), [2, 8]);
    assert_eq!([1, 2].map(|call| called(two, call)), [4, 8]);

    let missing = rt_link::link(
        &Options::default(),
        &[inputs[0], inputs[1], inputs[2], inputs[4]],
    );
    let error = missing.expect_err("an error").to_string();
    assert_eq!(error, "a.o: same is not defined");
}

#[test]
fn damaged_archives() {
    let program = program(&["one"]);
    let error = |library: &[u8]| {
        let inputs = [("a.o", &program[..]), ("one.a", library)];
        link(&inputs).err().expect("an error")
    };
    assert_eq!(
        error(&archive(&[("one.o", &["one"], b"text".to_vec())])),
        "one.a(one.o): Invalid ELF header size or alignment"
    );
    assert_eq!(error(&archive(&[])), "a.o: one is not defined");
    let mut without_table = b"!<arch>\n".to_vec();
    without_table.extend(&archive(&[("one.o", &[], member("one", 1, &[]))])[8 + 60 + 4..]);
    assert_eq!(
        error(&without_table),
        "one.a: the archive has no table of symbols"
    );
    let mut far = archive(&[("one.o", &["one"], member("one", 1, &[]))]);
    far[8 + 60 + 4] = 0x70;
    assert!(error(&far).starts_with("one.a: "));
    // The table says that it has more symbols than bytes.
    let mut long = archive(&[("one.o", &["one"], member("one", 1, &[]))]);
    long[8 + 60] = 0x70;
    assert!(error(&long).starts_with("one.a: "));
    // The name of the last symbol has no end.
    let mut open = archive(&[("one.o", &["one"], member("one", 1, &[]))]);
    let table = 8 + 60;
    open[table + 8..table + 12].copy_from_slice(b"ones");
    assert!(error(&open).starts_with("one.a: "));
    assert!(error(b"!<thin>\n").starts_with("one.a: "));
}
