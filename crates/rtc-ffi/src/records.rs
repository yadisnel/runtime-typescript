//! What a crate exports, from the file that `rt::export` writes while the crate is compiled.

use crate::tree::{Tree, parse};
use crate::types::Type;

/// The version of the records and of the calls of `contracts/ffi-calls.md` that this compiler knows.
pub const VERSION: &str = "1";

/// What a crate exports.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Exports {
    /// Its functions.
    pub functions: Vec<Function>,
    /// Its structs.
    pub structs: Vec<Struct>,
    /// Its enums.
    pub enums: Vec<Enum>,
}

/// Where a function runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Runs {
    /// On the core, and the program waits for it.
    Directly,
    /// On a thread of the pool, `blocking`, and it gives a promise.
    OnPool,
    /// On the core, `async`, and it gives a promise.
    InTurns,
}

/// A function.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Function {
    /// Its name.
    pub name: String,
    /// Its parameters.
    pub params: Vec<Field>,
    /// What it gives.
    pub result: Type,
    /// Where it runs.
    pub runs: Runs,
    /// It throws the error of a `Result`.
    pub fails: bool,
    /// It keeps no reference to its arguments.
    pub is_nocapture: bool,
    /// Its documentation.
    pub doc: String,
}

impl Function {
    /// Whether the program gets a promise.
    #[must_use]
    pub fn gives_promise(&self) -> bool {
        self.runs != Runs::Directly
    }
}

/// A parameter or a field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    /// Its name.
    pub name: String,
    /// Its type.
    pub ty: Type,
    /// Its documentation.
    pub doc: String,
}

/// A struct.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Struct {
    /// Its name.
    pub name: String,
    /// Its fields.
    pub fields: Vec<Field>,
    /// Its documentation.
    pub doc: String,
}

/// An enum.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Enum {
    /// Its name.
    pub name: String,
    /// Its variants, in their order.
    pub variants: Vec<Variant>,
    /// Its documentation.
    pub doc: String,
}

impl Enum {
    /// Whether no variant has a value, so that it is a union of texts.
    #[must_use]
    pub fn is_plain(&self) -> bool {
        self.variants.iter().all(|variant| variant.fields.is_empty())
    }
}

/// A variant of an enum.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Variant {
    /// Its name.
    pub name: String,
    /// Its fields; the value of a variant with one is `value`.
    pub fields: Vec<Field>,
    /// Its documentation.
    pub doc: String,
}

/// Why the records of a crate are of no use.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wrong {
    /// The crate was compiled against another version of `rt`.
    Version(String),
    /// A line is no record.
    Line(usize),
    /// An item names a type of the crate without `#[rt::export]`: the item and the type.
    Type(String, String),
}

/// The name of the file with the records of a crate: its name, with the `_` of the names of Rust, and the hash of the
/// folder of its manifest that `rt::export` writes, FNV-1a of 64 bits.
#[must_use]
pub fn file_name(crate_name: &str, folder: &str) -> String {
    let step = |hash: u64, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
    format!("{crate_name}-{:016x}.records", folder.bytes().fold(0xcbf2_9ce4_8422_2325, step))
}

/// Reads the records of a crate.
///
/// # Errors
///
/// See [`Wrong`].
pub fn read(text: &str) -> Result<Exports, Wrong> {
    let mut lines = text.lines().enumerate();
    let version = lines.next().and_then(|(_, line)| {
        let tree = parse(line)?;
        let ("records", [version]) = tree.named()? else { return None };
        version.word().map(str::to_owned)
    });
    let version = version.ok_or(Wrong::Line(1))?;
    if version != VERSION {
        return Err(Wrong::Version(version));
    }
    let mut exports = Exports::default();
    for (at, line) in lines {
        parse(line).and_then(|tree| add(&mut exports, &tree)).ok_or(Wrong::Line(at + 1))?;
    }
    known(&exports)?;
    Ok(exports)
}

fn add(exports: &mut Exports, tree: &Tree) -> Option<()> {
    let (kind, rest) = tree.named()?;
    let (name, rest) = rest.split_first()?;
    let (name, doc) = (name.word()?.to_owned(), doc(rest));
    match kind {
        "fn" => exports.functions.push(function(name, rest, doc)?),
        "struct" => exports.structs.push(Struct { name, fields: fields(part(rest, "fields")?)?, doc }),
        "enum" => {
            let variants = part(rest, "variants")?.iter().map(variant).collect::<Option<_>>()?;
            exports.enums.push(Enum { name, variants, doc });
        }
        _ => return None,
    }
    Some(())
}

/// The part of a record with a name.
fn part<'t>(parts: &'t [Tree], name: &str) -> Option<&'t [Tree]> {
    parts.iter().filter_map(Tree::named).find(|(found, _)| *found == name).map(|(_, rest)| rest)
}

fn doc(parts: &[Tree]) -> String {
    match part(parts, "doc") {
        Some([Tree::Text(text)]) => text.clone(),
        _ => String::new(),
    }
}

fn function(name: String, rest: &[Tree], doc: String) -> Option<Function> {
    let [result] = part(rest, "result")? else { return None };
    let has = |flag: &str| rest.iter().any(|part| part.word() == Some(flag));
    let runs = match (has("blocking"), has("async")) {
        (true, _) => Runs::OnPool,
        (false, true) => Runs::InTurns,
        (false, false) => Runs::Directly,
    };
    Some(Function {
        name,
        params: fields(part(rest, "params")?)?,
        result: Type::read(result)?,
        runs,
        fails: has("fails"),
        is_nocapture: has("nocapture"),
        doc,
    })
}

fn fields(parts: &[Tree]) -> Option<Vec<Field>> {
    let of = |tree: &Tree| {
        let (name, rest) = tree.named()?;
        Some(Field { name: name.to_owned(), ty: Type::read(rest.first()?)?, doc: doc(rest) })
    };
    // The documentation of a variant comes after its fields.
    parts.iter().filter(|part| part.named().is_none_or(|(name, rest)| !is_doc(name, rest))).map(of).collect()
}

fn is_doc(name: &str, rest: &[Tree]) -> bool {
    name == "doc" && matches!(rest, [Tree::Text(_)])
}

fn variant(tree: &Tree) -> Option<Variant> {
    let (kind, rest) = tree.named()?;
    let (name, rest) = rest.split_first()?;
    let fields = match kind {
        "unit" => Vec::new(),
        "fields" => fields(rest)?,
        "value" => vec![Field { name: "value".to_owned(), ty: Type::read(rest.first()?)?, doc: String::new() }],
        _ => return None,
    };
    Some(Variant { name: name.word()?.to_owned(), fields, doc: doc(rest) })
}

/// Checks that the crate exports every type that its items name.
fn known(exports: &Exports) -> Result<(), Wrong> {
    let is_known = |name: &str| {
        exports.structs.iter().any(|one| one.name == name) || exports.enums.iter().any(|one| one.name == name)
    };
    let check = |item: &str, types: &mut dyn Iterator<Item = &Type>| match types
        .filter_map(Type::names)
        .find(|name| !is_known(name))
    {
        Some(name) => Err(Wrong::Type(item.to_owned(), name.to_owned())),
        None => Ok(()),
    };
    for Function { name, params, result, .. } in &exports.functions {
        check(name, &mut params.iter().map(|param| &param.ty).chain([result]))?;
    }
    for Struct { name, fields, .. } in &exports.structs {
        check(name, &mut fields.iter().map(|field| &field.ty))?;
    }
    for Enum { name, variants, .. } in &exports.enums {
        check(name, &mut variants.iter().flat_map(|variant| &variant.fields).map(|field| &field.ty))?;
    }
    Ok(())
}
