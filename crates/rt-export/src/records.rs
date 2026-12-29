//! The records that rt reads: a line for each exported item, in the file of its crate in the folder that rt gives.

use std::env;
use std::fs::OpenOptions;
use std::io::Write as _;
use std::path::Path;
use std::sync::Mutex;

use rt_export_syn::proc_macro2::Span;
use rt_export_syn::syn::{self, Attribute, Expr, ExprLit, Lit, Meta};

/// The variable with the folder of the records. Without it, as when the author builds the crate alone, nothing is kept.
const FOLDER: &str = "RT_EXPORT_DIR";
/// The version of the records and of the calls of `contracts/ffi-calls.md`.
const VERSION: u32 = 1;

/// The crate whose file has been started by this run of the compiler.
static STARTED: Mutex<Option<String>> = Mutex::new(None);

/// The crate being compiled, as its symbols and its file are called.
pub(crate) fn crate_name() -> String {
    env::var("CARGO_CRATE_NAME").unwrap_or_else(|_| "crate".to_owned())
}

/// The file of the crate: its name, and a hash of its folder that tells it from others of that name, FNV-1a of 64 bits
/// (`contracts/ffi-calls.md`).
fn file_name(name: &str) -> String {
    let folder = env::var("CARGO_MANIFEST_DIR").unwrap_or_default();
    let step = |hash: u64, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
    format!("{name}-{:016x}.records", folder.bytes().fold(0xcbf2_9ce4_8422_2325, step))
}

/// Adds a record to the file of the crate.
pub(crate) fn keep(record: &str) -> syn::Result<()> {
    let Some(folder) = env::var_os(FOLDER) else { return Ok(()) };
    let name = crate_name();
    let path = Path::new(&folder).join(file_name(&name));
    let mut started = STARTED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let is_new = started.as_deref() != Some(name.as_str());
    let written = OpenOptions::new().create(true).write(true).append(!is_new).truncate(is_new).open(&path).and_then(
        |mut file| {
            if is_new {
                writeln!(file, "(records {VERSION})")?;
            }
            writeln!(file, "{record}")
        },
    );
    *started = Some(name);
    written.map_err(|error| {
        syn::Error::new(Span::call_site(), format!("`rt::export` cannot write `{}`: {error}", path.display()))
    })
}

/// A text of a record.
pub(crate) fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The documentation of an item, as a part of its record; empty without any.
pub(crate) fn documentation(attributes: &[Attribute]) -> String {
    let lines = attributes.iter().filter_map(|attribute| {
        let Meta::NameValue(pair) = &attribute.meta else { return None };
        let Expr::Lit(ExprLit { lit: Lit::Str(text), .. }) = &pair.value else { return None };
        let line = text.value();
        pair.path.is_ident("doc").then(|| line.strip_prefix(' ').unwrap_or(&line).trim_end().to_owned())
    });
    let text = lines.collect::<Vec<_>>().join("\n");
    if text.is_empty() { String::new() } else { format!(" (doc {})", quoted(&text)) }
}
