//! The declarations of the standard library that M0 programs use: the members of `string`, `number` and
//! arrays, and the globals `console`, `Math`, `undefined`, `NaN` and `Infinity`, with the types the official
//! library declarations give them. Generic members (`map`, `reduce`) come with generics in M1.

use crate::intern::{Interner, Parameter, Signature, Type, TypeId, well_known};

/// A parameter: name, type, optional, rest.
type Param = (&'static str, TypeId, bool, bool);

/// The type of a function.
pub fn function(types: &mut Interner, params: &[Param], ret: TypeId) -> TypeId {
    let params = params
        .iter()
        .map(|(name, ty, optional, rest)| Parameter {
            name: (*name).to_owned(),
            ty: *ty,
            optional: *optional,
            rest: *rest,
        })
        .collect();
    types.intern(Type::Object { properties: Vec::new(), calls: vec![Signature::new(params, ret)] })
}

fn array_of(types: &mut Interner, element: TypeId) -> TypeId {
    types.intern(Type::Array { element, readonly: false })
}

/// The names of the members of `string`, those of Annex B included: its type declares them.
pub const STRING_MEMBERS: &[&str] = &[
    "anchor",
    "at",
    "big",
    "blink",
    "bold",
    "charAt",
    "charCodeAt",
    "codePointAt",
    "concat",
    "endsWith",
    "fixed",
    "fontcolor",
    "fontsize",
    "includes",
    "indexOf",
    "isWellFormed",
    "italics",
    "lastIndexOf",
    "length",
    "link",
    "localeCompare",
    "match",
    "matchAll",
    "normalize",
    "padEnd",
    "padStart",
    "repeat",
    "replace",
    "replaceAll",
    "search",
    "slice",
    "small",
    "split",
    "startsWith",
    "strike",
    "sub",
    "substr",
    "substring",
    "sup",
    "toLocaleLowerCase",
    "toLocaleUpperCase",
    "toLowerCase",
    "toString",
    "toUpperCase",
    "toWellFormed",
    "trim",
    "trimEnd",
    "trimLeft",
    "trimRight",
    "trimStart",
    "valueOf",
];

/// The names of the members of `number`.
pub const NUMBER_MEMBERS: &[&str] =
    &["toExponential", "toFixed", "toLocaleString", "toPrecision", "toString", "valueOf"];

/// `toLocaleString` of a number or a `bigint`: the locales, then the format's options.
fn locale_text(types: &mut Interner) -> TypeId {
    let any = well_known::ERROR;
    function(types, &[("locales", any, true, false), ("options", any, true, false)], well_known::STRING)
}

/// The type of the member `name` of `bigint`.
pub fn bigint_member(types: &mut Interner, name: &str) -> Option<TypeId> {
    match name {
        "toString" => Some(function(types, &[("radix", well_known::NUMBER, true, false)], well_known::STRING)),
        "toLocaleString" => Some(locale_text(types)),
        "valueOf" => Some(function(types, &[], well_known::BIGINT)),
        _ => object_member(types, name),
    }
}

/// The type of the member `name` of `boolean`.
pub fn boolean_member(types: &mut Interner, name: &str) -> Option<TypeId> {
    match name {
        "valueOf" => Some(function(types, &[], well_known::BOOLEAN)),
        _ => object_member(types, name),
    }
}

/// The type of the member `name` of `number`.
pub fn number_member(types: &mut Interner, name: &str) -> Option<TypeId> {
    match name {
        "toFixed" | "toExponential" => {
            Some(function(types, &[("fractionDigits", well_known::NUMBER, true, false)], well_known::STRING))
        }
        "toPrecision" => Some(function(types, &[("precision", well_known::NUMBER, true, false)], well_known::STRING)),
        "toLocaleString" => Some(locale_text(types)),
        "valueOf" => Some(function(types, &[], well_known::NUMBER)),
        "toString" => Some(function(types, &[("radix", well_known::NUMBER, true, false)], well_known::STRING)),
        _ => object_member(types, name),
    }
}

/// The names of the members of a readonly array, as the library of ES2024 declares them.
pub const READONLY_ARRAY_MEMBERS: &[&str] = &[
    "at",
    "concat",
    "entries",
    "every",
    "filter",
    "find",
    "findIndex",
    "findLast",
    "findLastIndex",
    "flat",
    "flatMap",
    "forEach",
    "includes",
    "indexOf",
    "join",
    "keys",
    "lastIndexOf",
    "length",
    "map",
    "reduce",
    "reduceRight",
    "slice",
    "some",
    "toLocaleString",
    "toReversed",
    "toSorted",
    "toSpliced",
    "toString",
    "values",
    "with",
];

/// The names of the members only a mutable array has.
pub const MUTATING_ARRAY_MEMBERS: &[&str] =
    &["copyWithin", "fill", "pop", "push", "reverse", "shift", "sort", "splice", "unshift"];

/// The names of the globals.
pub const GLOBALS: &[&str] = &["BigInt", "Infinity", "NaN", "Symbol", "console", "undefined"];

/// The well-known symbols, members of `Symbol`.
const WELL_KNOWN_SYMBOLS: [&str; 15] = [
    "asyncDispose",
    "asyncIterator",
    "dispose",
    "hasInstance",
    "isConcatSpreadable",
    "iterator",
    "match",
    "matchAll",
    "replace",
    "search",
    "species",
    "split",
    "toPrimitive",
    "toStringTag",
    "unscopables",
];

/// A member of a `symbol`: `description`, and `toString` and `valueOf` as every value has them.
pub fn symbol_member(types: &mut Interner, name: &str) -> Option<TypeId> {
    match name {
        "description" => Some(types.union(&[well_known::STRING, well_known::UNDEFINED])),
        "valueOf" => Some(function(types, &[], well_known::SYMBOL)),
        _ => object_member(types, name),
    }
}

/// The global `Symbol`: called, it makes a symbol (it cannot be constructed); its members are the well-known
/// symbols, `for` and `keyFor`.
fn symbol_constructor(types: &mut Interner) -> TypeId {
    use crate::intern::Property;
    let description = types.union(&[well_known::STRING, well_known::NUMBER, well_known::UNDEFINED]);
    let call = function(types, &[("description", description, true, false)], well_known::SYMBOL);
    let calls = match types.get(call) {
        Type::Object { calls, .. } => calls.clone(),
        _ => Vec::new(),
    };
    let for_key = function(types, &[("key", well_known::STRING, false, false)], well_known::SYMBOL);
    let key = types.union(&[well_known::STRING, well_known::UNDEFINED]);
    let key_for = function(types, &[("sym", well_known::SYMBOL, false, false)], key);
    let mut properties: Vec<Property> = WELL_KNOWN_SYMBOLS
        .iter()
        .map(|name| Property { readonly: true, ..Property::new(*name, well_known::SYMBOL) })
        .collect();
    properties.push(Property::new("for", for_key));
    properties.push(Property::new("keyFor", key_for));
    properties.sort_by(|a, b| a.name.cmp(&b.name));
    let constructor = types.intern(Type::Object { properties, calls });
    types.set_name(constructor, "SymbolConstructor");
    constructor
}

/// The global `BigInt`: called, it makes a `bigint` (it cannot be constructed); `asIntN` and `asUintN` wrap one to a
/// number of bits.
fn bigint_function(types: &mut Interner) -> TypeId {
    use crate::intern::Property;
    use well_known::{BIGINT, BOOLEAN, NUMBER, STRING};
    let value = types.union(&[BIGINT, BOOLEAN, NUMBER, STRING]);
    let call = function(types, &[("value", value, false, false)], BIGINT);
    let calls = match types.get(call) {
        Type::Object { calls, .. } => calls.clone(),
        _ => Vec::new(),
    };
    let wrap = function(types, &[("bits", NUMBER, false, false), ("int", BIGINT, false, false)], BIGINT);
    let properties = vec![Property::new("asIntN", wrap), Property::new("asUintN", wrap)];
    types.intern(Type::Object { properties, calls })
}

/// The methods of `console`, in the order of their names.
fn console_methods(types: &mut Interner) -> Vec<crate::intern::Property> {
    use crate::intern::Property;
    use well_known::{BOOLEAN, NULL, NUMBER, STRING, UNKNOWN, VOID};
    let data = array_of(types, UNKNOWN);
    let names = array_of(types, STRING);
    let depth = types.union(&[NUMBER, NULL]);
    let depth = Property { optional: true, ..Property::new("depth", depth) };
    let options = types.intern(Type::Object { properties: vec![depth], calls: Vec::new() });
    let rest = ("data", data, false, true);
    let label = ("label", STRING, true, false);
    let any = function(types, &[rest], VOID);
    let labelled = function(types, &[label], VOID);
    let assert = function(types, &[("condition", BOOLEAN, true, false), rest], VOID);
    let dir = function(types, &[("item", UNKNOWN, true, false), ("options", options, true, false)], VOID);
    let group_end = function(types, &[], VOID);
    let table = function(types, &[("tabularData", UNKNOWN, true, false), ("properties", names, true, false)], VOID);
    let time_log = function(types, &[label, rest], VOID);
    let methods = [
        ("assert", assert),
        ("count", labelled),
        ("countReset", labelled),
        ("debug", any),
        ("dir", dir),
        ("error", any),
        ("group", any),
        ("groupEnd", group_end),
        ("info", any),
        ("log", any),
        ("table", table),
        ("time", labelled),
        ("timeEnd", labelled),
        ("timeLog", time_log),
        ("trace", any),
        ("warn", any),
    ];
    methods.into_iter().map(|(name, ty)| Property::new(name, ty)).collect()
}

/// The type of the global `name`.
pub fn global(types: &mut Interner, name: &str) -> Option<TypeId> {
    let ty = match name {
        "undefined" => well_known::UNDEFINED,
        "NaN" | "Infinity" => well_known::NUMBER,
        "Symbol" => symbol_constructor(types),
        "BigInt" => bigint_function(types),
        "console" => {
            let properties = console_methods(types);
            types.intern(Type::Object { properties, calls: Vec::new() })
        }
        _ => return None,
    };
    Some(ty)
}

/// The type and value names of the library declarations of an rt project (`data/lib-names.txt`).
const LIB_NAMES: &str = include_str!("../data/lib-names.txt");

/// The names of [`LIB_NAMES`], types and values apart, sorted.
fn lib_names() -> &'static (Vec<&'static str>, Vec<&'static str>) {
    static NAMES: std::sync::OnceLock<(Vec<&'static str>, Vec<&'static str>)> = std::sync::OnceLock::new();
    NAMES.get_or_init(|| {
        let lines = LIB_NAMES.lines().filter(|line| !line.starts_with('#'));
        let mut types = Vec::new();
        let mut values = Vec::new();
        let mut in_values = false;
        for line in lines {
            if line == "====" {
                in_values = true;
            } else if in_values {
                values.push(line);
            } else {
                types.push(line);
            }
        }
        types.sort_unstable();
        values.sort_unstable();
        (types, values)
    })
}

/// The names of the types the library declares, sorted.
pub fn lib_types() -> &'static [&'static str] {
    &lib_names().0
}

/// Whether the library declares a type named `name`.
pub fn lib_type(name: &str) -> bool {
    lib_names().0.binary_search(&name).is_ok()
}

/// Whether the library declares a value named `name`.
pub fn lib_value(name: &str) -> bool {
    lib_names().1.binary_search(&name).is_ok()
}

/// A member every object has from `Object.prototype`: `toString` and `toLocaleString` give a string; the others'
/// types come with the library's declarations and read as the error type.
pub fn object_member(types: &mut Interner, name: &str) -> Option<TypeId> {
    match name {
        "toString" | "toLocaleString" => Some(function(types, &[], well_known::STRING)),
        "hasOwnProperty" | "propertyIsEnumerable" => {
            let key = types.union(&[well_known::STRING, well_known::NUMBER, well_known::SYMBOL]);
            Some(function(types, &[("v", key, false, false)], well_known::BOOLEAN))
        }
        "valueOf" | "isPrototypeOf" | "constructor" => Some(well_known::ERROR),
        _ => None,
    }
}
