//! The module that `crate:<name>` is: the types of the crate and a function for each of its own, which passes the
//! arguments as `contracts/ffi-calls.md` says.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use crate::records::{Enum, Exports, Field, Function, Struct, Variant};
use crate::types::Type;

/// Names that a crate may use and that a declaration of the module may not have: words of the language, and what the
/// module itself needs.
const RESERVED: [&str; 61] = [
    "Bytes",
    "Handle",
    "Promise",
    "Reader",
    "Uint8Array",
    "Writer",
    "arguments",
    "await",
    "boolean",
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "debugger",
    "default",
    "delete",
    "do",
    "else",
    "enum",
    "eval",
    "export",
    "extends",
    "f32",
    "f64",
    "false",
    "finally",
    "for",
    "from",
    "function",
    "i32",
    "i64",
    "if",
    "implements",
    "import",
    "in",
    "instanceof",
    "interface",
    "let",
    "new",
    "null",
    "package",
    "private",
    "protected",
    "public",
    "return",
    "static",
    "string",
    "super",
    "switch",
    "this",
    "throw",
    "true",
    "try",
    "typeof",
    "undefined",
    "var",
    "void",
    "with",
    "yield",
];

/// The names of `rt:ffi` that a module uses. None can be a name of a crate, except the types, which are reserved.
const LIBRARY: [&str; 11] = [
    "Bytes",
    "Reader",
    "Writer",
    "ffiCount",
    "ffiGiven",
    "ffiNoVariant",
    "ffiPart",
    "ffiPutBytes",
    "ffiPutCount",
    "ffiPutText",
    "ffiSettled",
];

/// The prefix of the functions of the shims.
pub const SYMBOLS: &str = rt_names::NATIVE_PREFIX;

/// The symbol of the shim of a function; `crate_name` has the `_` of the names of Rust.
#[must_use]
pub fn symbol(crate_name: &str, function: &str) -> String {
    format!("{SYMBOLS}{crate_name}_{function}")
}

/// The name of an item in the module, which has a `$` when it is a word of the language.
fn local(name: &str) -> String {
    if is_reserved(name) { format!("{name}$") } else { name.to_owned() }
}

fn is_reserved(name: &str) -> bool {
    RESERVED.contains(&name) || name.starts_with("ffi")
}

/// The text of a module, line by line.
struct Module {
    crate_name: String,
    text: String,
}

/// The files of `crate:<name>`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Files {
    /// The module, `<name>.ts`.
    pub module: String,
    /// The declarations of the shims, `<name>/native.ts`.
    pub native: String,
}

/// The files of the crate `name`, as the manifest has it.
#[must_use]
pub fn files(name: &str, exports: &Exports) -> Files {
    files_from(name, &format!("the crate `{name}`"), &name.replace('-', "_"), exports)
}

/// The files of `c:<name>`, whose functions the crate `crate_name` calls.
#[must_use]
pub fn files_of_c(name: &str, crate_name: &str, exports: &Exports) -> Files {
    files_from(name, &format!("the declaration of `c:{name}`"), &crate_name.replace('-', "_"), exports)
}

fn files_from(name: &str, origin: &str, crate_name: &str, exports: &Exports) -> Files {
    let mut native = Module { crate_name: crate_name.to_owned(), text: String::new() };
    native.line(&format!("// `rt check` writes this file from {origin}."));
    native.line("import { type Handle } from \"rt:ffi\";\n");
    exports.functions.iter().for_each(|one| native.shim(one));
    Files { module: module(name, origin, crate_name.to_owned(), exports), native: native.text }
}

fn module(name: &str, origin: &str, crate_name: String, exports: &Exports) -> String {
    let mut out = Module { crate_name, text: String::new() };
    out.line(&format!("// `rt check` writes this file from {origin}."));
    out.line("import {");
    for name in LIBRARY {
        out.line(&format!("  {name},"));
    }
    out.line("} from \"rt:ffi\";");
    if !exports.functions.is_empty() {
        out.line("import {");
        for one in &exports.functions {
            out.line(&format!("  {},", symbol(&out.crate_name, &one.name)));
        }
        out.line(&format!("}} from \"./{name}/native\";"));
    }
    exports.structs.iter().for_each(|one| out.interface(one));
    exports.enums.iter().for_each(|one| out.union(one));
    exports.functions.iter().for_each(|one| out.function(one));
    exports.structs.iter().for_each(|one| out.copies_of_struct(one));
    exports.enums.iter().for_each(|one| out.copies_of_enum(one));
    for ty in parts(exports).values() {
        out.copies_of_part(ty);
    }
    out.renamed(exports);
    out.text
}

/// The options and lists that are copied, by the end of the names of their functions.
fn parts(exports: &Exports) -> BTreeMap<String, Type> {
    let mut out = BTreeMap::new();
    let of_functions = exports.functions.iter().flat_map(|one| one.params.iter().map(|p| &p.ty).chain([&one.result]));
    let of_structs = exports.structs.iter().flat_map(|one| &one.fields).map(|field| &field.ty);
    let of_enums = exports.enums.iter().flat_map(|one| &one.variants).flat_map(|v| &v.fields).map(|field| &field.ty);
    for ty in of_functions.chain(of_structs).chain(of_enums) {
        let mut next = Some(ty);
        while let Some(ty) = next {
            next = match ty {
                Type::Option(of) | Type::List(of) => {
                    out.insert(ty.tag(), ty.clone());
                    Some(of)
                }
                _ => None,
            };
        }
    }
    out
}

/// The statement that adds `value` to the writer `to`.
fn put(ty: &Type, value: &str) -> String {
    match ty {
        Type::Unit => String::new(),
        Type::Number(number) => format!("to.{}({value});", number.method()),
        Type::Boolean => format!("to.u8({value} ? 1 : 0);"),
        Type::Text => format!("ffiPutText(to, {value});"),
        Type::Bytes | Type::BytesMut => format!("ffiPutBytes(to, {value});"),
        Type::Option(_) | Type::List(_) | Type::Named(_) => format!("put${}(to, {value});", ty.tag()),
    }
}

/// The expression that reads a value from the reader `from`.
fn take(ty: &Type) -> String {
    match ty {
        Type::Unit => "undefined".to_owned(),
        Type::Number(number) => format!("from.{}()", number.method()),
        Type::Boolean => "from.u8() !== 0".to_owned(),
        Type::Text => "from.text(ffiCount(from))".to_owned(),
        Type::Bytes | Type::BytesMut => "from.bytes(ffiCount(from))".to_owned(),
        Type::Option(_) | Type::List(_) | Type::Named(_) => format!("take${}(from)", ty.tag()),
    }
}

/// The fields of an object, each with its value read in its turn.
fn taken_fields(fields: &[Field]) -> String {
    let fields: Vec<String> = fields.iter().map(|field| format!("{}: {}", field.name, take(&field.ty))).collect();
    fields.join(", ")
}

impl Module {
    fn line(&mut self, line: &str) {
        self.text.push_str(line);
        self.text.push('\n');
    }

    fn doc(&mut self, indent: &str, doc: &str) {
        let doc = doc.replace("*/", "*\\/");
        let lines: Vec<&str> = doc.lines().collect();
        match lines.as_slice() {
            [] => {}
            [line] => self.line(&format!("{indent}/** {line} */")),
            lines => {
                self.line(&format!("{indent}/**"));
                for line in lines {
                    self.line(format!("{indent} * {line}").trim_end());
                }
                self.line(&format!("{indent} */"));
            }
        }
    }

    /// `export` for an item whose name is right as it is; the others are exported at the end.
    fn head(&mut self, name: &str, doc: &str) -> &'static str {
        self.line("");
        self.doc("", doc);
        if is_reserved(name) { "" } else { "export " }
    }

    fn interface(&mut self, one: &Struct) {
        let export = self.head(&one.name, &one.doc);
        self.line(&format!("{export}interface {} {{", local(&one.name)));
        for field in &one.fields {
            self.doc("  ", &field.doc);
            self.line(&format!("  {}: {};", field.name, field.ty.given_as(&local)));
        }
        self.line("}");
    }

    fn union(&mut self, one: &Enum) {
        let export = self.head(&one.name, &one.doc);
        self.line(&format!("{export}type {} =", local(&one.name)));
        let is_plain = one.is_plain();
        for (at, variant) in one.variants.iter().enumerate() {
            self.doc("  ", &variant.doc);
            let end = if at + 1 == one.variants.len() { ";" } else { "" };
            let member = if is_plain { format!("\"{}\"", variant.name) } else { member(variant) };
            self.line(&format!("  | {member}{end}"));
        }
    }

    fn function(&mut self, one: &Function) {
        let export = self.head(&one.name, &one.doc);
        let params: Vec<String> =
            one.params.iter().map(|p| format!("{}: {}", local(&p.name), p.ty.taken_as(&local))).collect();
        let (params, result) = (params.join(", "), one.result.given_as(&local));
        let (word, result) =
            if one.gives_promise() { ("async function", format!("Promise<{result}>")) } else { ("function", result) };
        self.line(&format!("{export}{word} {}({params}): {result} {{", local(&one.name)));
        let mut args = Vec::new();
        for (at, param) in one.params.iter().enumerate() {
            args.push(self.argument(at, param));
        }
        let call = format!("{}({})", symbol(&self.crate_name, &one.name), args.join(", "));
        self.result(one, &call);
        self.line("}");
    }

    /// Makes what a parameter needs, and gives the arguments of the shim that it is.
    fn argument(&mut self, at: usize, param: &Field) -> String {
        let name = local(&param.name);
        match &param.ty {
            Type::Unit | Type::Number(_) | Type::Boolean | Type::Text => return name,
            Type::Bytes | Type::BytesMut => self.line(&format!("  const part${at} = ffiPart({name});")),
            Type::Option(_) | Type::List(_) | Type::Named(_) => {
                self.line(&format!("  const to${at} = new Writer();"));
                self.line(&format!("  put${}(to${at}, {name});", param.ty.tag()));
                self.line(&format!("  const part${at} = ffiPart(to${at}.finish());"));
            }
        }
        format!("part${at}.bytes, part${at}.start, part${at}.length")
    }

    fn result(&mut self, one: &Function, call: &str) {
        let left = if one.gives_promise() { format!("await ffiSettled({call})") } else { call.to_owned() };
        let value = match &one.result {
            Type::Unit => return self.line(&format!("  {left};")),
            Type::Number(_) | Type::Boolean | Type::Text if !one.gives_promise() => left,
            Type::Text => format!("({left}).toText()"),
            Type::Bytes | Type::BytesMut if one.gives_promise() => left,
            Type::Bytes | Type::BytesMut => format!("ffiGiven({left})"),
            ty => {
                let bytes = if one.gives_promise() { left } else { format!("ffiGiven({left})") };
                self.line(&format!("  const from = new Reader({bytes});"));
                take(ty)
            }
        };
        self.line(&format!("  return {value};"));
    }

    /// The declaration of the shim of a function.
    fn shim(&mut self, one: &Function) {
        let mut params = Vec::new();
        for (at, param) in one.params.iter().enumerate() {
            match &param.ty {
                Type::Unit | Type::Number(_) | Type::Boolean | Type::Text => {
                    params.push(format!("value{at}: {}", param.ty.given()));
                }
                _ => params.push(format!("bytes{at}: Handle, start{at}: i64, length{at}: i64")),
            }
        }
        let result = match &one.result {
            _ if one.gives_promise() => "i64".to_owned(),
            ty @ (Type::Unit | Type::Number(_) | Type::Boolean | Type::Text) => ty.given(),
            _ => "Handle".to_owned(),
        };
        let name = symbol(&self.crate_name, &one.name);
        self.line(&format!("export declare function {name}({}): {result};", params.join(", ")));
    }

    fn copies_of_struct(&mut self, one: &Struct) {
        let (name, tag) = (local(&one.name), Type::Named(one.name.clone()).tag());
        self.put_head(&tag, &name);
        one.fields
            .iter()
            .for_each(|field| self.line(&format!("  {}", put(&field.ty, &format!("value.{}", field.name)))));
        self.line("}");
        self.take_head(&tag, &name);
        self.line(&format!("  return {{ {} }};", taken_fields(&one.fields)));
        self.line("}");
    }

    fn put_head(&mut self, tag: &str, ty: &str) {
        self.line("");
        self.line(&format!("function put${tag}(to: Writer, value: {ty}): void {{"));
    }

    fn take_head(&mut self, tag: &str, ty: &str) {
        self.line("");
        self.line(&format!("function take${tag}(from: Reader): {ty} {{"));
    }

    fn copies_of_enum(&mut self, one: &Enum) {
        let (name, tag) = (local(&one.name), Type::Named(one.name.clone()).tag());
        let is_plain = one.is_plain();
        self.put_head(&tag, &name);
        self.line(if is_plain { "  switch (value) {" } else { "  switch (value.kind) {" });
        for (at, variant) in one.variants.iter().enumerate() {
            self.line(&format!("    case \"{}\":", variant.name));
            self.line(&format!("      to.u32le({at});"));
            for field in &variant.fields {
                self.line(&format!("      {}", put(&field.ty, &format!("value.{}", field.name))));
            }
            self.line("      break;");
        }
        self.line("  }");
        self.line("}");
        self.take_head(&tag, &name);
        self.line("  const variant = from.u32le();");
        self.line("  switch (variant) {");
        for (at, variant) in one.variants.iter().enumerate() {
            self.line(&format!("    case {at}:"));
            let kind = format!("\"{}\"", variant.name);
            let value = match variant.fields.as_slice() {
                _ if is_plain => kind,
                [] => format!("{{ kind: {kind} }}"),
                fields => format!("{{ kind: {kind}, {} }}", taken_fields(fields)),
            };
            self.line(&format!("      return {value};"));
        }
        self.line("    default:");
        self.line("      throw ffiNoVariant(variant);");
        self.line("  }");
        self.line("}");
    }

    fn copies_of_part(&mut self, ty: &Type) {
        let (tag, given, taken) = (ty.tag(), ty.given_as(&local), ty.taken_as(&local));
        self.put_head(&tag, &taken);
        match ty {
            Type::Option(of) => {
                self.line("  to.u8(value === undefined ? 0 : 1);");
                self.line("  if (value !== undefined) {");
                self.line(&format!("    {}", put(of, "value")));
                self.line("  }");
            }
            Type::List(of) => {
                self.line("  ffiPutCount(to, value);");
                self.line("  for (const one of value) {");
                self.line(&format!("    {}", put(of, "one")));
                self.line("  }");
            }
            _ => {}
        }
        self.line("}");
        self.take_head(&tag, &given);
        match ty {
            Type::Option(of) => self.line(&format!("  return from.u8() === 0 ? undefined : {};", take(of))),
            Type::List(of) => {
                self.line(&format!("  const list: {given} = [];"));
                self.line("  for (let left = ffiCount(from); left > 0; left--) {");
                self.line(&format!("    list.push({});", take(of)));
                self.line("  }");
                self.line("  return list;");
            }
            _ => {}
        }
        self.line("}");
    }

    /// Exports with its name each item whose name is a word of the language.
    fn renamed(&mut self, exports: &Exports) {
        let types = exports.structs.iter().map(|one| &one.name).chain(exports.enums.iter().map(|one| &one.name));
        let types = types.map(|name| (name, "type "));
        let all = exports.functions.iter().map(|one| (&one.name, "")).chain(types);
        let mut names = BTreeSet::new();
        for (name, kind) in all.filter(|(name, _)| is_reserved(name)) {
            names.insert(format!("{kind}{name}$ as {name}"));
        }
        if !names.is_empty() {
            let names: Vec<String> = names.into_iter().collect();
            let _ = write!(self.text, "\nexport {{ {} }};\n", names.join(", "));
        }
    }
}

/// A member of the union of an enum with values.
fn member(variant: &Variant) -> String {
    let mut out = format!("{{ kind: \"{}\"", variant.name);
    for field in &variant.fields {
        let _ = write!(out, "; {}: {}", field.name, field.ty.given_as(&local));
    }
    out + " }"
}
