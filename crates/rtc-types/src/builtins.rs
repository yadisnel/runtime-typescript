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
    types.intern(Type::Object {
        properties: Vec::new(),
        calls: vec![Signature { params, ret, type_params: Vec::new(), predicate: None, method: false, this: None }],
    })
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
    "localeCompare",
    "padEnd",
    "padStart",
    "repeat",
    "replace",
    "slice",
    "split",
    "startsWith",
    "substring",
    "toLocaleLowerCase",
    "toLocaleUpperCase",
    "toLowerCase",
    "toUpperCase",
    "trim",
];

/// The members the library gives strings that rt does not declare.
const UNDECLARED_STRING_MEMBERS: &[&str] = &[
    "codePointAt",
    "isWellFormed",
    "match",
    "matchAll",
    "normalize",
    "replaceAll",
    "search",
    "toWellFormed",
    "trimEnd",
    "trimStart",
];

/// Whether strings have a member `name` of which rt knows no type.
pub fn is_undeclared_string_member(name: &str) -> bool {
    UNDECLARED_STRING_MEMBERS.contains(&name)
}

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
        "toLocaleLowerCase" | "toLocaleUpperCase" => function(types, &[("locales", well_known::ERROR, true, false)], S),
        "localeCompare" => {
            let (locales, options) =
                (("locales", well_known::ERROR, true, false), ("options", well_known::ERROR, true, false));
            function(types, &[("that", S, false, false), locales, options], N)
        }
        _ => return None,
    };
    Some(ty)
}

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

/// The type of the member `name` of an array of `element`, `readonly` or not. The members whose result depends on a
/// type argument (`map`, `flatMap`, `flat`, `reduce`, `reduceRight`) give their callbacks the element type and
/// return the error type until generics are checked (T014); iterators come with the library's declarations.
pub fn array_member(types: &mut Interner, element: TypeId, readonly: bool, name: &str) -> Option<TypeId> {
    use well_known::{BOOLEAN as B, NUMBER as N};
    if !READONLY_ARRAY_MEMBERS.contains(&name) && (readonly || !MUTATING_ARRAY_MEMBERS.contains(&name)) {
        return None;
    }
    let this_array = types.intern(Type::Array { element, readonly });
    let mutable = array_of(types, element);
    let maybe = types.union(&[element, well_known::UNDEFINED]);
    let walk = |types: &mut Interner, ret| {
        function(
            types,
            &[("value", element, false, false), ("index", N, false, false), ("array", this_array, false, false)],
            ret,
        )
    };
    let ty = match name {
        "length" => N,
        "at" => function(types, &[("index", N, false, false)], maybe),
        "every" | "some" | "filter" | "find" | "findLast" | "findIndex" | "findLastIndex" => {
            let predicate = walk(types, well_known::UNKNOWN);
            let ret = match name {
                "every" | "some" => B,
                "filter" => mutable,
                "find" | "findLast" => maybe,
                _ => N,
            };
            function(types, &[("predicate", predicate, false, false)], ret)
        }
        "forEach" => {
            let callback = walk(types, well_known::VOID);
            function(types, &[("callbackfn", callback, false, false)], well_known::VOID)
        }
        "map" | "flatMap" | "reduce" | "reduceRight" | "flat" => array_generic_member(types, element, this_array, name),
        _ => return Some(array_other_member(types, element, this_array, name)),
    };
    Some(ty)
}

/// The names of the globals.
pub const GLOBALS: &[&str] = &["BigInt", "Infinity", "Math", "NaN", "Symbol", "console", "undefined"];

/// The well-known symbols, members of `Symbol`.
const WELL_KNOWN_SYMBOLS: [&str; 16] = [
    "asyncDispose",
    "asyncIterator",
    "dispose",
    "hasInstance",
    "isConcatSpreadable",
    "iterator",
    "match",
    "matchAll",
    "metadata",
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
    types.intern(Type::Object { properties, calls })
}

/// The functions of `Math` that take one number.
const MATH_FUNCTIONS: [&str; 28] = [
    "abs", "acos", "acosh", "asin", "asinh", "atan", "atanh", "cbrt", "ceil", "clz32", "cos", "cosh", "exp", "expm1",
    "floor", "fround", "log", "log10", "log1p", "log2", "round", "sign", "sin", "sinh", "sqrt", "tan", "tanh", "trunc",
];

/// The constants of `Math`.
const MATH_CONSTANTS: [&str; 8] = ["E", "LN10", "LN2", "LOG10E", "LOG2E", "PI", "SQRT1_2", "SQRT2"];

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

/// The type of the global `name`.
pub fn global(types: &mut Interner, name: &str) -> Option<TypeId> {
    use crate::intern::Property;
    let ty = match name {
        "undefined" => well_known::UNDEFINED,
        "NaN" | "Infinity" => well_known::NUMBER,
        "Symbol" => symbol_constructor(types),
        "BigInt" => bigint_function(types),
        "console" => {
            let data = array_of(types, well_known::UNKNOWN);
            let log = function(types, &[("data", data, false, true)], well_known::VOID);
            let properties = ["error", "info", "log", "warn"].iter().map(|name| Property::new(*name, log)).collect();
            types.intern(Type::Object { properties, calls: Vec::new() })
        }
        "Math" => {
            let n = well_known::NUMBER;
            let one = function(types, &[("x", n, false, false)], n);
            let values = array_of(types, n);
            let many = function(types, &[("values", values, false, true)], n);
            let random = function(types, &[], n);
            let pow = function(types, &[("x", n, false, false), ("y", n, false, false)], n);
            let atan2 = function(types, &[("y", n, false, false), ("x", n, false, false)], n);
            let others = [("atan2", atan2), ("hypot", many), ("imul", pow), ("max", many), ("min", many), ("pow", pow)];
            let named = MATH_FUNCTIONS.iter().map(|name| (*name, one)).chain(others).chain([("random", random)]);
            let mut properties: Vec<Property> = named.map(|(name, ty)| Property::new(name, ty)).collect();
            let constants = MATH_CONSTANTS.iter();
            properties.extend(constants.map(|name| Property { readonly: true, ..Property::new(*name, n) }));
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

/// A member every object has from `Object.prototype`: `toString` and `toLocaleString` give a string; the others'
/// types come with the library's declarations and read as the error type.
pub fn object_member(types: &mut Interner, name: &str) -> Option<TypeId> {
    match name {
        "toString" | "toLocaleString" => Some(function(types, &[], well_known::STRING)),
        "valueOf" | "hasOwnProperty" | "isPrototypeOf" | "propertyIsEnumerable" | "constructor" => {
            Some(well_known::ERROR)
        }
        _ => None,
    }
}

/// A member every function has: `call`, `apply`, `bind` and `prototype`, whose types come with the library's
/// declarations and read as the error type, `length` and `name`.
pub fn function_member(name: &str) -> Option<TypeId> {
    match name {
        "call" | "apply" | "bind" | "prototype" => Some(well_known::ERROR),
        "length" => Some(well_known::NUMBER),
        "name" => Some(well_known::STRING),
        _ => None,
    }
}

/// The members of an array that search, convert or change it, and `slice`.
fn array_other_member(types: &mut Interner, element: TypeId, this_array: TypeId, name: &str) -> TypeId {
    use well_known::{BOOLEAN as B, NUMBER as N, STRING as S};
    let mutable = array_of(types, element);
    let maybe = types.union(&[element, well_known::UNDEFINED]);
    match name {
        "includes" | "indexOf" | "lastIndexOf" => {
            let ret = if name == "includes" { B } else { N };
            function(types, &[("searchElement", element, false, false), ("fromIndex", N, true, false)], ret)
        }
        "join" => function(types, &[("separator", S, true, false)], S),
        "toString" => function(types, &[], S),
        "toLocaleString" => locale_text(types),
        "concat" => {
            let items = array_of(types, well_known::ERROR);
            function(types, &[("items", items, false, true)], mutable)
        }
        "entries" | "keys" | "values" => function(types, &[], well_known::ERROR),
        "toReversed" => function(types, &[], mutable),
        "toSorted" | "sort" => {
            let compare = function(types, &[("a", element, false, false), ("b", element, false, false)], N);
            let ret = if name == "sort" { this_array } else { mutable };
            function(types, &[("compareFn", compare, true, false)], ret)
        }
        "toSpliced" | "splice" => {
            let items = array_of(types, element);
            function(
                types,
                &[("start", N, false, false), ("deleteCount", N, true, false), ("items", items, false, true)],
                mutable,
            )
        }
        "with" => function(types, &[("index", N, false, false), ("value", element, false, false)], mutable),
        "copyWithin" => function(
            types,
            &[("target", N, false, false), ("start", N, false, false), ("end", N, true, false)],
            this_array,
        ),
        "fill" => function(
            types,
            &[("value", element, false, false), ("start", N, true, false), ("end", N, true, false)],
            this_array,
        ),
        "pop" | "shift" => function(types, &[], maybe),
        "push" | "unshift" => function(types, &[("items", mutable, false, true)], N),
        "reverse" => function(types, &[], this_array),
        _ => function(types, &[("start", N, true, false), ("end", N, true, false)], mutable),
    }
}

/// The members of an array whose result depends on a type argument: their callbacks get the element type and they
/// return the error type until generics are checked (T014).
fn array_generic_member(types: &mut Interner, element: TypeId, this_array: TypeId, name: &str) -> TypeId {
    use well_known::NUMBER as N;
    let walk = |types: &mut Interner, ret| {
        function(
            types,
            &[("value", element, false, false), ("index", N, false, false), ("array", this_array, false, false)],
            ret,
        )
    };
    match name {
        "map" | "flatMap" => {
            let callback = walk(types, well_known::UNKNOWN);
            let ret = array_of(types, well_known::ERROR);
            function(types, &[("callbackfn", callback, false, false)], ret)
        }
        "reduce" | "reduceRight" => {
            let callback = function(
                types,
                &[
                    ("previousValue", well_known::ERROR, false, false),
                    ("currentValue", element, false, false),
                    ("currentIndex", N, false, false),
                    ("array", this_array, false, false),
                ],
                well_known::UNKNOWN,
            );
            let initial = ("initialValue", well_known::ERROR, true, false);
            function(types, &[("callbackfn", callback, false, false), initial], well_known::ERROR)
        }
        _ => {
            let ret = array_of(types, well_known::ERROR);
            function(types, &[("depth", N, true, false)], ret)
        }
    }
}
