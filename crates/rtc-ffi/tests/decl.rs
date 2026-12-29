//! The declarations of the C libraries (060, "c library declarations").

use rtc_ffi::decl::{Type, Wrong, read, source};
use rtc_ffi::types::Number;

const ZLIB: &str = "\
// zlib, of the system.
declare module \"c:zlib\" {
  export function crc32(crc: u32, buf: Bytes, len: u32): u32 /* @link z @header zlib.h */;
  function fill(into: Uint8Array, type: u8,): void; // @link z @link other
  /** Waits. @blocking */
  export function zlibVersion(): string;
  export function found(name: string, is_loud: boolean): string | undefined;
}
declare module 'c:empty-one' {}
";

#[test]
fn the_functions_of_a_library_with_what_their_comments_say() {
    let [zlib, empty] = &read(ZLIB).expect("a right file")[..] else { panic!("two libraries") };
    assert_eq!((&*zlib.name, &*empty.name, empty.functions.len()), ("zlib", "empty-one", 0));
    assert_eq!(zlib.links, ["z", "other"]);
    let [crc32, fill, version, found] = &zlib.functions[..] else { panic!("four functions") };
    let u32 = Type::Number(Number::U32);
    assert_eq!(crc32.params, [("crc".to_owned(), u32), ("buf".to_owned(), Type::Bytes), ("len".to_owned(), u32)]);
    assert_eq!((crc32.result, &*crc32.header, crc32.is_blocking), (u32, "zlib.h", false));
    assert_eq!((fill.result, &*fill.header, fill.is_blocking), (Type::Void, "", false));
    assert_eq!((version.result, version.is_blocking), (Type::Text, true));
    assert_eq!((found.result, found.is_blocking), (Type::MaybeText, false));
}

#[test]
fn the_crate_that_calls_them() {
    let all = read(ZLIB).expect("a right file");
    let text = source(&all[0]);
    let has = |part: &str| assert!(text.contains(part), "{part}\n\n{text}");
    has("    #[link(name = \"z\")]\n    unsafe extern \"C\" {}\n");
    has("        pub fn r#crc32(r#crc: u32, r#buf: *const u8, r#len: u32) -> u32;\n");
    has("/// `crc32` of `<zlib.h>`.\n#[rt::export]\npub fn r#crc32(r#crc: u32, r#buf: &[u8], r#len: u32) -> u32 {\n");
    has("let given = unsafe { c::r#crc32(r#crc, r#buf.as_ptr(), r#len) };\n    given\n}");
    has("pub fn r#fill(r#into: &mut [u8], r#type: u8) -> () {\n");
    has("#[rt::export(blocking)]\npub fn r#zlibVersion() -> Result<String, Box<dyn std::error::Error>> {\n");
    has("    let r#name = std::ffi::CString::new(r#name)?;\n");
    has("    Ok((!given.is_null()).then(|| unsafe { std::ffi::CStr::from_ptr(given) }");
}

#[test]
fn what_is_wrong_is_told_at_its_place() {
    let wrong = |text: &str| {
        let Wrong { message, at, is_type } = read(text).expect_err("an error");
        (message, text[at].to_owned(), is_type)
    };
    let module = |inside: &str| format!("declare module \"c:a\" {{ {inside} }}");
    assert_eq!(wrong("export {}"), ("`declare` goes here".to_owned(), "export".to_owned(), false));
    assert_eq!(wrong("declare module \"zlib\" {}").1, "\"zlib\"");
    assert_eq!(wrong("declare module \"c:Z\" {}").1, "\"c:Z\"");
    assert_eq!(wrong("declare module \"c:a\" {"), ("`function` goes here".to_owned(), String::new(), false));
    assert_eq!(wrong(&module("function f(a: number): void;")).1, "number");
    assert_eq!(wrong(&module("function f(a: void): void;")), ("a parameter has a value".into(), "void".into(), true));
    let bytes = wrong(&module("function f(): Bytes;"));
    assert!(bytes.0.contains("`Uint8Array` to fill") && bytes.2);
    assert_eq!(wrong(&module("function f(a: u8 b: u8): void;")).1, "b");
    assert_eq!(wrong(&module("function 1(): void;")).0, "the name of a function goes here");
    assert_eq!(wrong(&module("function f(\"a\": u8): void;")).0, "the name of a parameter goes here");
}
