//! The module that `crate:<name>` is.

use rtc_ffi::module::{Files, files};
use rtc_ffi::records::read;

/// The records of the crate of the tests of `rt-export`.
const CALLS: &str = include_str!("calls.records");

fn calls() -> Files {
    files("calls", &read(CALLS).expect("records"))
}

fn of(items: &str) -> String {
    files("a", &read(&format!("(records 1)\n{items}\n")).expect("records")).module
}

#[track_caller]
fn has(module: &str, part: &str) {
    assert!(module.contains(part), "no\n{part}\nin\n{module}");
}

#[test]
fn a_scalar_or_a_text_goes_straight_to_the_shim() {
    let Files { module: calls, native } = calls();
    has(&calls, "export function add(a: i32, b: i32): i32 {\n  return rt_ffi_calls_add(a, b);\n}");
    has(&native, "export declare function rt_ffi_calls_add(value0: i32, value1: i32): i32;");
    has(&calls, "export function shout(text: string): string {\n  return rt_ffi_calls_shout(text);\n}");
    has(&calls, "export function nothing(): void {\n  rt_ffi_calls_nothing();\n}");
}

#[test]
fn bytes_go_where_they_are() {
    let Files { module: calls, native } = calls();
    let thumbnail = "/** The first `width` bytes of an image. */
export function thumbnail(png: Bytes | Uint8Array, width: u32): Bytes {
  const part$0 = ffiPart(png);
  return ffiGiven(rt_ffi_calls_thumbnail(part$0.bytes, part$0.start, part$0.length, width));
}";
    has(&calls, thumbnail);
    let shim = "rt_ffi_calls_thumbnail(bytes0: Handle, start0: i64, length0: i64, value1: u32): Handle;";
    has(&native, shim);
    has(&calls, "export function fill(bytes: Uint8Array, with$: u8): void {");
}

#[test]
fn a_promise_waits_for_the_job_of_the_shim() {
    let calls = calls().module;
    let later = "): Promise<Bytes> {
  const part$0 = ffiPart(png);
  return await ffiSettled(rt_ffi_calls_thumbnail_later(part$0.bytes, part$0.start, part$0.length, name, width));
}";
    has(&calls, later);
    has(&calls, "return (await ffiSettled(rt_ffi_calls_echoed(text, times))).toText();");
    let size = "  const from = new Reader(await ffiSettled(rt_ffi_calls_size_of(text)));\n  return take$$Size(from);";
    has(&calls, size);
}

#[test]
fn a_struct_an_enum_a_list_and_an_option_are_copied_by_parts() {
    let calls = calls().module;
    has(&calls, "export interface Size {\n  /** In pixels. */\n  width: u32;\n  height: u32;\n}");
    let shape = "export type Shape =
  | { kind: \"Empty\" }
  | { kind: \"Circle\"; radius: f64; tags: string[] }
  | { kind: \"Box\"; value: Size };";
    has(&calls, shape);
    has(&calls, "export type Colour =\n  | \"Red\"\n  | \"Green\";");
    has(&calls, "      return { kind: \"Circle\", radius: from.f64le(), tags: take$ListText(from) };");
    has(&calls, "export function found(texts: readonly string[], wanted: string): u32 | undefined {");
    has(&calls, "  return from.u8() === 0 ? undefined : from.u32le();");
}

#[test]
fn a_name_that_is_a_word_of_the_language_is_exported_as_it_is() {
    let module = of(
        "(fn new (params (delete i32)) (result (named Promise)))\n(struct Promise (fields (default (list (option (named Promise))))))",
    );
    has(&module, "\nfunction new$(delete$: i32): Promise$ {");
    has(&module, "  default: (Promise$ | undefined)[];");
    has(&module, "export { new$ as new, type Promise$ as Promise };");
}

#[test]
fn a_parameter_may_have_the_name_of_the_reader() {
    let module = of("(fn next (params (from (option u32))) (result (option u32)))");
    has(&module, "function next(from$: u32 | undefined): u32 | undefined {");
    has(&module, "  const from = new Reader(");
}

#[test]
fn a_crate_with_a_hyphen_has_the_symbols_of_rust() {
    let exports = read("(records 1)\n(fn a (params) (result unit))\n").expect("records");
    let files = files("b-c", &exports);
    has(&files.module, "import {\n  rt_ffi_b_c_a,\n} from \"./b-c/native\";");
    has(&files.native, "export declare function rt_ffi_b_c_a(): void;");
}

#[test]
fn a_documentation_does_not_end_its_comment() {
    let module = of("(fn a (params) (result unit) (doc \"One */ two.\\n\\nThree.\"))");
    has(&module, "/**\n * One *\\/ two.\n *\n * Three.\n */\nexport function a(): void {");
}
