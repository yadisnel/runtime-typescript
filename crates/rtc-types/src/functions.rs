//! The server functions of a program: what its `*.server.ts` files export that `query`, `action`,
//! `formAction` or `stream` of `rt:http` made. A module that no one writes gives them to the server, between it and the
//! application. In a program of tests it gives them to `testServer`, between it and the module that `rt test` writes.

use std::collections::HashMap;
use std::fmt::Write as _;

use crate::File;
use crate::binder::Checker;
use crate::codes;
use crate::ir::{Callable, FunctionKind, ServerFunction, ServerFunctions};
use crate::links::Links;
use crate::signature::Signatures;
use crate::wire::{Coder, Former, PARTS, WireForm};

/// The name of the module.
pub const FUNCTIONS: &str = "rt:functions.ts";

/// What the name of a file with server functions ends with.
const SERVER: &str = ".server.ts";
/// What the names of the files of the standard library begin with.
const LIBRARY: &str = "rt:";
/// What the names of the files with the classes of the functions begin with.
const CLASSES: &str = "rt:http/f";
/// The module that answers the requests to them.
pub const ANSWERS: &str = "rt:http/functions.ts";
/// The specifiers of [`ANSWERS`] and of the module that the application calls when there are no functions.
const ANSWERS_SPECIFIER: &str = "rt:http/functions";
pub(crate) const SERVE_SPECIFIER: &str = "rt:web/serve";
pub(crate) const SERVE: &str = "rt:web/serve.ts";

/// The module that gives an application to the tests of a program, and its specifier.
const HOST: &str = "rt:test/host.ts";
const HOST_SPECIFIER: &str = "rt:test/host";

const HEAD: &str = "import { serve as start, type Application } from \"rt:web/serve\";
import { withFunctions, type Exported } from \"rt:http/functions\";
";
const TAIL: &str = "];
let whole: Application | undefined;

export function serve(application: Application): Promise<void> {
  whole ??= withFunctions(ALL, application);
  return start(whole);
}
";

const HEAD_OF_TESTS: &str = "import { host as start, type Open } from \"rt:test/host\";
import { type Exported } from \"rt:http/functions\";
";
const TAIL_OF_TESTS: &str = "];

export function host(open: Open): void {
  start(open, ALL);
}
";

/// The place of [`FUNCTIONS`] in a program.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Between {
    /// Its index.
    pub file: usize,
    /// The index of the module that calls it: the one of the application, or the one that `rt test` writes.
    pub caller: usize,
    /// Whether it is the second one.
    pub is_of_tests: bool,
}

/// The module of `files` that gives an application to the tests of a program, if it has one. Only what `rt test` and
/// `rt mcp` write imports [`HOST`].
pub(crate) fn host(files: &[File<'_>], links: &Links) -> Option<usize> {
    let host = files.iter().position(|file| file.name == HOST)?;
    let own = files.iter().enumerate().filter(|(_, file)| !file.name.starts_with(LIBRARY));
    own.map(|(at, _)| at).find(|at| links.target(*at, HOST_SPECIFIER) == Some(host))
}

/// Makes what `caller` imports from [`HOST`] come from the module `functions`.
pub(crate) fn go_between(links: &mut Links, caller: usize, functions: usize) {
    links.lead(caller, HOST_SPECIFIER, functions);
}

/// The digits of base 32 (RFC 4648), in lower case.
const DIGITS: &[u8; 32] = b"abcdefghijklmnopqrstuvwxyz234567";
/// How many digits a hash of 64 bits has.
const LENGTH: usize = 13;
const BITS: usize = 5;

/// Whether the program of `files` may have server functions.
pub(crate) fn may_have(files: &[File<'_>]) -> bool {
    files.iter().any(|file| file.name == ANSWERS) && files.iter().any(|file| is_server_only(file.name))
}

fn is_server_only(name: &str) -> bool {
    name.ends_with(SERVER) && !name.starts_with(LIBRARY)
}

/// The modules that the imports of [`FUNCTIONS`] lead to; the one of the file `n` is `rt:fn/n`.
pub(crate) fn imports(files: &[File<'_>]) -> HashMap<String, usize> {
    let at = |name: &str| files.iter().position(|file| file.name == name);
    let library = [(SERVE_SPECIFIER, SERVE), (ANSWERS_SPECIFIER, ANSWERS), (HOST_SPECIFIER, HOST)];
    let library = library.into_iter().filter_map(|(specifier, name)| Some((specifier.to_owned(), at(name)?)));
    let own = files.iter().enumerate().filter(|(_, file)| is_server_only(file.name));
    library.chain(own.map(|(at, _)| (specifier(at), at))).collect()
}

fn specifier(file: usize) -> String {
    format!("rt:fn/{file}")
}

/// The server functions that the browser can call: those that the program serves, or those of its `files` when it has no
/// application.
pub(crate) fn callable(checker: &mut Checker, files: &[File<'_>], served: Option<&ServerFunctions>) -> Callable {
    if let Some(ServerFunctions { all, forms, .. }) = served {
        return Callable { all: all.clone(), forms: forms.clone() };
    }
    let mut all = find(checker, files);
    let forms = forms(checker, &mut all);
    Callable { all, forms }
}

/// The server functions that the checked modules `files` export, in the order of the files and of their names.
pub(crate) fn find(checker: &mut Checker, files: &[File<'_>]) -> Vec<ServerFunction> {
    let mut found = Vec::new();
    for (file, File { name: path, .. }) in files.iter().enumerate().filter(|(_, file)| is_server_only(file.name)) {
        let mut exports = checker.export_types(file);
        exports.sort_by(|(one, _), (other, _)| one.cmp(other));
        for (export, ty) in exports {
            let ty = checker.types.expand(ty);
            let Some((kind, class)) = kind_of(checker, ty) else { continue };
            let params = &checker.classes[class].construct.type_params;
            let given = checker.types.origin(ty).unwrap_or_default();
            let given = |param: &u32| given.iter().find(|(of, _)| of == param).map(|(_, ty)| *ty);
            let [Some(input), Some(output)] = [0, 1].map(|at| params.get(at).and_then(given)) else { continue };
            let signature = Signatures::new(checker).of(&[input, output]);
            let name = name_of(path, &export, &signature);
            let (input_form, output_form) = Default::default();
            found.push(ServerFunction { file, export, name, kind, input, output, input_form, output_form });
        }
    }
    found
}

/// What the objects of type `ty` are, with their class.
fn kind_of(checker: &Checker, ty: crate::intern::TypeId) -> Option<(FunctionKind, usize)> {
    let place = checker.types.class_place(ty)?;
    let class = checker.classes.get(place)?;
    let kind = FunctionKind::ALL.into_iter().find(|kind| kind.class() == class.name)?;
    checker.modules[class.file].name.starts_with(CLASSES).then_some((kind, place))
}

/// The name of a function in its URL: the BLAKE3 of its file, its export and its signature, cut to 64 bits.
fn name_of(path: &str, export: &str, signature: &str) -> String {
    let hash = rt_blake3::hash(format!("{path}\n{export}\n{signature}").as_bytes());
    let bits = |at: usize| hash[at / 8] >> (7 - at % 8) & 1;
    // The last digit has the last 4 bits and a zero.
    let bit = |at: usize| if at < 64 { bits(at) } else { 0 };
    let digit = |place: usize| (0..BITS).fold(0, |digit, at| digit << 1 | bit(place * BITS + at));
    (0..LENGTH).map(|place| char::from(DIGITS[usize::from(digit(place))])).collect()
}

/// What reads the inputs of the functions `found` and writes their outputs. A type that has no form in JSON is reported at
/// the function.
pub(crate) fn code(checker: &mut Checker, found: &[ServerFunction]) -> String {
    let mut coder = Coder::new(checker);
    let mut wrong = Vec::new();
    for (at, function) in found.iter().enumerate() {
        if let Err((is_output, refused)) = coder.function(&format!("f{at}"), function) {
            wrong.push((function, is_output, refused));
        }
    }
    let code = coder.finish();
    for (function, is_output, refused) in wrong {
        let whose = if is_output { "output" } else { "input" };
        let place = if refused.path.is_empty() { String::new() } else { format!("'{}' in the ", refused.path) };
        let shown = checker.types.display(refused.ty);
        let start = if place.is_empty() { "The " } else { "" };
        let message =
            format!("{start}{place}{whose} of '{}' has no form in JSON: its type is '{shown}'.", function.export);
        let symbols = checker.export_symbols(function.file);
        let Some((_, symbol)) = symbols.into_iter().find(|(name, _)| *name == function.export) else { continue };
        let (file, at) = (checker.symbols[symbol].file, checker.symbols[symbol].decl);
        let outer = std::mem::replace(&mut checker.file, file);
        checker.report(codes::FN_NOT_SERIALIZABLE, at, message);
        checker.file = outer;
    }
    code
}

/// Gives each function of `found` the forms of its input and its output, and gives those that they name by their place. A
/// type without a form has an error already.
pub(crate) fn forms(checker: &mut Checker, found: &mut [ServerFunction]) -> Vec<WireForm> {
    let mut former = Former::new(checker);
    for function in found {
        let mut form = |ty| former.part(ty).unwrap_or_default().form;
        (function.input_form, function.output_form) = (form(function.input), form(function.output));
    }
    former.finish()
}

/// The text of [`FUNCTIONS`], with the `code` of the values of each function, for the server or for the tests.
pub(crate) fn text(files: &[File<'_>], found: &[ServerFunction], code: &str, is_of_tests: bool) -> String {
    let (head, tail) = if is_of_tests { (HEAD_OF_TESTS, TAIL_OF_TESTS) } else { (HEAD, TAIL) };
    let mut out = head.to_owned();
    for (at, function) in found.iter().enumerate() {
        let (export, from) = (&function.export, specifier(function.file));
        writeln!(out, "import {{ {export} as f{at} }} from {from:?};").expect("a text takes what is written in it");
    }
    out.push_str(PARTS);
    out.push('\n');
    out.push_str(code);
    out.push_str("\nconst ALL: readonly Exported[] = [\n");
    for (at, function) in found.iter().enumerate() {
        let label = format!("{}#{}", files[function.file].name, function.export);
        writeln!(out, "  {{ name: {:?}, label: {label:?}, of: f{at} }},", function.name)
            .expect("a text takes what is written in it");
    }
    out.push_str(tail);
    out
}
