//! The declarations of the standard library that M0 programs use (007 FR-012): the members of `string`, `number` and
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
    types.intern(Type::Object { properties: Vec::new(), calls: vec![Signature { params, ret }] })
}

fn array_of(types: &mut Interner, element: TypeId) -> TypeId {
    types.intern(Type::Array { element, readonly: false })
}

/// The names of the members of `string`, for spelling suggestions.
pub const STRING_MEMBERS: &[&str] = &[
    "at",
    "charAt",
    "charCodeAt",
    "concat",
    "endsWith",
    "includes",
    "indexOf",
    "length",
    "padEnd",
    "padStart",
    "repeat",
    "replace",
    "slice",
    "split",
    "startsWith",
    "substring",
    "toLowerCase",
    "toUpperCase",
    "trim",
];

/// The type of the member `name` of `string`.
pub fn string_member(types: &mut Interner, name: &str) -> Option<TypeId> {
    use well_known::{BOOLEAN as B, NUMBER as N, STRING as S};
    let n_opt = |name| (name, N, true, false);
    let ty = match name {
        "length" => N,
        "at" => {
            let ret = types.union(&[S, well_known::UNDEFINED]);
            function(types, &[("index", N, false, false)], ret)
        }
        "charAt" => function(types, &[("pos", N, false, false)], S),
        "charCodeAt" => function(types, &[("index", N, false, false)], N),
        "concat" => {
            let rest = array_of(types, S);
            function(types, &[("strings", rest, false, true)], S)
        }
        "endsWith" | "startsWith" | "includes" => {
            function(types, &[("searchString", S, false, false), n_opt("position")], B)
        }
        "indexOf" => function(types, &[("searchString", S, false, false), n_opt("position")], N),
        "padEnd" | "padStart" => function(types, &[("maxLength", N, false, false), ("fillString", S, true, false)], S),
        "repeat" => function(types, &[("count", N, false, false)], S),
        "replace" => function(types, &[("searchValue", S, false, false), ("replaceValue", S, false, false)], S),
        "slice" => function(types, &[n_opt("start"), n_opt("end")], S),
        "split" => {
            let ret = array_of(types, S);
            function(types, &[("separator", S, false, false), n_opt("limit")], ret)
        }
        "substring" => function(types, &[("start", N, false, false), n_opt("end")], S),
        "toLowerCase" | "toUpperCase" | "trim" => function(types, &[], S),
        _ => return None,
    };
    Some(ty)
}

/// The names of the members of `number`.
pub const NUMBER_MEMBERS: &[&str] = &["toFixed", "toString"];

/// The type of the member `name` of `number`.
pub fn number_member(types: &mut Interner, name: &str) -> Option<TypeId> {
    match name {
        "toFixed" => Some(function(types, &[("fractionDigits", well_known::NUMBER, true, false)], well_known::STRING)),
        "toString" => Some(function(types, &[("radix", well_known::NUMBER, true, false)], well_known::STRING)),
        _ => None,
    }
}

/// The names of the members of a readonly array.
pub const READONLY_ARRAY_MEMBERS: &[&str] =
    &["at", "filter", "forEach", "includes", "indexOf", "join", "length", "slice"];

/// The names of the members of a mutable array: those of a readonly one and the mutators.
pub const ARRAY_MEMBERS: &[&str] =
    &["at", "filter", "forEach", "includes", "indexOf", "join", "length", "pop", "push", "reverse", "shift", "slice"];

/// The type of the member `name` of an array of `element`, `readonly` or not.
pub fn array_member(types: &mut Interner, element: TypeId, readonly: bool, name: &str) -> Option<TypeId> {
    use well_known::{BOOLEAN as B, NUMBER as N, STRING as S};
    let members = if readonly { READONLY_ARRAY_MEMBERS } else { ARRAY_MEMBERS };
    if !members.contains(&name) {
        return None;
    }
    let this_array = types.intern(Type::Array { element, readonly });
    let mutable = array_of(types, element);
    let maybe = types.union(&[element, well_known::UNDEFINED]);
    let ty = match name {
        "length" => N,
        "at" => function(types, &[("index", N, false, false)], maybe),
        "filter" => {
            let predicate = function(
                types,
                &[("value", element, false, false), ("index", N, false, false), ("array", this_array, false, false)],
                well_known::UNKNOWN,
            );
            function(types, &[("predicate", predicate, false, false)], mutable)
        }
        "forEach" => {
            let callback = function(
                types,
                &[("value", element, false, false), ("index", N, false, false), ("array", this_array, false, false)],
                well_known::VOID,
            );
            function(types, &[("callbackfn", callback, false, false)], well_known::VOID)
        }
        "includes" => function(types, &[("searchElement", element, false, false), ("fromIndex", N, true, false)], B),
        "indexOf" => function(types, &[("searchElement", element, false, false), ("fromIndex", N, true, false)], N),
        "join" => function(types, &[("separator", S, true, false)], S),
        "pop" | "shift" => function(types, &[], maybe),
        "push" => function(types, &[("items", mutable, false, true)], N),
        "reverse" => function(types, &[], mutable),
        _ => function(types, &[("start", N, true, false), ("end", N, true, false)], mutable),
    };
    Some(ty)
}

/// The names of the globals.
pub const GLOBALS: &[&str] = &["Infinity", "Math", "NaN", "console", "undefined"];

/// The type of the global `name`.
pub fn global(types: &mut Interner, name: &str) -> Option<TypeId> {
    use crate::intern::Property;
    let ty = match name {
        "undefined" => well_known::UNDEFINED,
        "NaN" | "Infinity" => well_known::NUMBER,
        "console" => {
            let data = array_of(types, well_known::UNKNOWN);
            let log = function(types, &[("data", data, false, true)], well_known::VOID);
            let properties = ["error", "info", "log", "warn"]
                .iter()
                .map(|name| Property { name: (*name).to_owned(), ty: log, optional: false, readonly: false })
                .collect();
            types.intern(Type::Object { properties, calls: Vec::new() })
        }
        "Math" => {
            let n = well_known::NUMBER;
            let one = function(types, &[("x", n, false, false)], n);
            let values = array_of(types, n);
            let many = function(types, &[("values", values, false, true)], n);
            let random = function(types, &[], n);
            let pow = function(types, &[("x", n, false, false), ("y", n, false, false)], n);
            let mut properties: Vec<Property> = [
                ("abs", one),
                ("ceil", one),
                ("floor", one),
                ("max", many),
                ("min", many),
                ("pow", pow),
                ("random", random),
                ("round", one),
                ("sqrt", one),
            ]
            .iter()
            .map(|(name, ty)| Property { name: (*name).to_owned(), ty: *ty, optional: false, readonly: false })
            .collect();
            properties.push(Property { name: "PI".to_owned(), ty: n, optional: false, readonly: true });
            properties.sort_by(|a, b| a.name.cmp(&b.name));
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

/// Whether the library declares a type named `name`.
pub fn lib_type(name: &str) -> bool {
    lib_names().0.binary_search(&name).is_ok()
}

/// Whether the library declares a value named `name`.
pub fn lib_value(name: &str) -> bool {
    lib_names().1.binary_search(&name).is_ok()
}

/// A member every function has: `call`, `apply` and `bind`, whose types come with the library's declarations and
/// read as the error type, `length` and `name`.
pub fn function_member(name: &str) -> Option<TypeId> {
    match name {
        "call" | "apply" | "bind" => Some(well_known::ERROR),
        "length" => Some(well_known::NUMBER),
        "name" => Some(well_known::STRING),
        _ => None,
    }
}
