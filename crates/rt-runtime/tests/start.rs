//! What an executable does before its cores start (013 FR-005, FR-011): the options that print a text of the manifest,
//! and the types of the program.

use std::ffi::OsString;

use rt_runtime::start::{DamagedManifest, Text, arguments, register_types, set_arguments};

fn words(words: &[&str]) -> Vec<OsString> {
    words.iter().map(OsString::from).collect()
}

/// The section as `contracts/sections.md` of 013 describes it.
fn manifest(texts: [&[u8]; 3]) -> Vec<u8> {
    let mut out = b"RTMF\x01\0\0\0".to_vec();
    let mut at = 56;
    for text in texts {
        out.extend(u64::to_le_bytes(at));
        out.extend(u64::to_le_bytes(text.len() as u64));
        at += text.len() as u64;
    }
    out.extend(texts.concat());
    out
}

#[test]
fn an_option_is_the_first_argument() {
    assert_eq!(Text::asked(&words(&["app", "--rt-info"])), Some(Text::Info));
    assert_eq!(Text::asked(&words(&["app", "--rt-sbom", "x"])), Some(Text::Sbom));
    assert_eq!(Text::asked(&words(&["app", "--rt-licenses"])), Some(Text::Licenses));
    for other in [&["app"][..], &[], &["app", "--rt-other"], &["app", "serve", "--rt-info"]] {
        assert_eq!(Text::asked(&words(other)), None, "{other:?}");
    }
}

#[test]
fn each_text_of_the_manifest() {
    let section = manifest([b"{\"name\":\"hola\"}", b"", "año".as_bytes()]);
    assert_eq!(Text::Info.of(&section), Ok("{\"name\":\"hola\"}"));
    assert_eq!(Text::Sbom.of(&section), Ok(""));
    assert_eq!(Text::Licenses.of(&section), Ok("año"));
}

#[test]
fn a_damaged_manifest_is_an_error() {
    let good = manifest([b"info", b"sbom", b"text"]);
    let with = |at: usize, value: u8| {
        let mut section = good.clone();
        section[at] = value;
        section
    };
    for (section, what) in [
        (Vec::new(), "no section"),
        (with(0, b'X'), "another magic"),
        (with(4, 2), "another version"),
        (with(40, 200), "a place after the end"),
        (with(48, 5), "a length after the end"),
        (with(55, 0xff), "a length that does not fit"),
        (with(good.len() - 1, 0xff), "not UTF-8"),
        (good[..50].to_vec(), "a header cut short"),
    ] {
        assert_eq!(Text::Licenses.of(&section), Err(DamagedManifest), "{what}");
    }
    assert!(DamagedManifest.to_string().contains(".rt_manifest"));
}

#[test]
fn the_arguments_are_the_first_ones_given() {
    set_arguments(words(&["app", "one"]));
    set_arguments(words(&["other"]));
    assert_eq!(arguments(), words(&["app", "one"]));
}

#[test]
fn the_types_of_the_program_reach_the_collector() {
    use rt_gc::{Heap, TypeInfo};
    const TYPES: &[u32] = &[300, 24, 2, 8, 17, 0, 0, 301, 8, 0, 300, 24, 2, 8, 17];
    register_types(&[]);
    register_types(TYPES);
    Heap::init_core(0, usize::MAX);
    assert_eq!(TypeInfo::of(300), TypeInfo { size: 24, pointer_offsets: &[8, 17] });
    assert_eq!(TypeInfo::of(301), TypeInfo { size: 8, pointer_offsets: &[] });
}

#[test]
#[should_panic(expected = "type 302 is cut short")]
fn a_type_without_its_fields() {
    register_types(&[302, 8]);
}

#[test]
#[should_panic(expected = "type 303 is cut short")]
fn a_type_without_its_pointers() {
    register_types(&[303, 24, 2, 8]);
}
