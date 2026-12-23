//! What the native functions of the language core and the web standards do with the values they get, for the escape
//! analysis and the purity analysis (`contracts/escape-rules.md`). A name that is not here may keep every argument, so
//! what it gets lives on the core's heap.

/// What a native function does with its arguments and its receiver.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Native {
    /// Where the arguments go.
    pub arguments: Arguments,
    /// What it returns.
    pub result: Returned,
    /// What it calls a function argument with, if it calls one before it returns.
    pub callback: Option<Callback>,
    /// Whether it has no effect outside its receiver, its arguments and its result.
    pub pure: bool,
}

/// Where a native function puts its arguments.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Arguments {
    /// Nowhere: it reads them.
    Read,
    /// In its receiver.
    Receiver,
    /// In what it returns.
    Result,
    /// What they hold goes in what it returns.
    ResultHolds,
    /// The others, and what they hold, in the first.
    FirstHolds,
    /// Anywhere.
    Kept,
}

/// What a native function returns.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Returned {
    /// A value that is not a reference.
    Scalar,
    /// A new string.
    String,
    /// A new object that holds what its arguments rule says.
    Fresh,
    /// A new object that holds what the receiver holds.
    Copy,
    /// The same, and it holds others made with it: the strings of `split`, the pairs of `entries`.
    Made,
    /// Something the receiver holds.
    Element,
    /// The receiver.
    Receiver,
    /// Something the first argument holds.
    ArgumentElement,
    /// The first argument.
    Argument,
    /// What its callback returned last, or its second argument.
    Accumulated,
    /// Anything.
    Anything,
}

/// How a native function uses the function it is given.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Callback {
    /// With an element, its index and the receiver; what it returns is a scalar.
    Element,
    /// The same; what it returns goes in the result.
    ElementToResult,
    /// With two elements.
    Pair,
    /// With what it returned last, an element, its index and the receiver.
    Accumulate,
    /// With what the promise it is called on holds, once it settles; what it returns goes in the result.
    Settled,
    /// With the two functions that settle the promise it makes.
    Executor,
    /// With an element of the first argument; what it returns goes in the result.
    ArgumentElementToResult,
}

const fn native(arguments: Arguments, result: Returned) -> Native {
    Native { arguments, result, callback: None, pure: true }
}

const fn with(callback: Callback, result: Returned) -> Native {
    Native { arguments: Arguments::Read, result, callback: Some(callback), pure: true }
}

/// Native code nothing is known of.
pub const OPAQUE: Native =
    Native { arguments: Arguments::Kept, result: Returned::Anything, callback: None, pure: false };

/// A native function that reads its arguments and prints or sends something.
const REPORTS: Native = Native { pure: false, ..native(Arguments::Read, Returned::Scalar) };

/// The method `name` of an object of the language core or of the web standards; none for a name not known.
#[must_use]
pub fn method(name: &str) -> Option<Native> {
    use Arguments::{Read, Receiver, ResultHolds};
    Some(match name {
        "at" | "get" | "pop" | "shift" | "[Symbol.iterator]" => native(Read, Returned::Element),
        "push" | "unshift" | "append" => native(Receiver, Returned::Scalar),
        "set" | "add" | "fill" => native(Receiver, Returned::Receiver),
        "splice" => native(Receiver, Returned::Copy),
        "concat" | "with" | "toSpliced" => native(ResultHolds, Returned::Copy),
        "slice" | "toReversed" | "flat" | "values" | "next" => native(Read, Returned::Copy),
        "split" | "match" | "exec" | "formData" | "keys" | "entries" => native(Read, Returned::Made),
        "reverse" | "copyWithin" => native(Read, Returned::Receiver),
        "map" | "flatMap" => with(Callback::ElementToResult, Returned::Fresh),
        "filter" => with(Callback::Element, Returned::Copy),
        "forEach" | "some" | "every" | "findIndex" | "findLastIndex" => with(Callback::Element, Returned::Scalar),
        "find" | "findLast" => with(Callback::Element, Returned::Element),
        "sort" => with(Callback::Pair, Returned::Receiver),
        "toSorted" => with(Callback::Pair, Returned::Copy),
        "reduce" | "reduceRight" => with(Callback::Accumulate, Returned::Accumulated),
        "then" | "catch" | "finally" => with(Callback::Settled, Returned::Copy),
        _ => return scalar_method(name),
    })
}

/// The methods that return a scalar or a string.
fn scalar_method(name: &str) -> Option<Native> {
    Some(match name {
        "length" | "size" | "has" | "delete" | "clear" | "includes" | "indexOf" | "lastIndexOf" | "startsWith"
        | "endsWith" | "charCodeAt" | "codePointAt" | "localeCompare" | "test" | "getTime" | "getFullYear"
        | "getMonth" | "getDate" | "getDay" | "getHours" | "getMinutes" | "getSeconds" | "getMilliseconds"
        | "hasOwnProperty" => native(Arguments::Read, Returned::Scalar),
        "join" | "toString" | "toFixed" | "toPrecision" | "toExponential" | "toLocaleString" | "toUpperCase"
        | "toLowerCase" | "toLocaleUpperCase" | "toLocaleLowerCase" | "trim" | "trimStart" | "trimEnd" | "padStart"
        | "padEnd" | "repeat" | "replace" | "replaceAll" | "substring" | "charAt" | "normalize" | "toISOString"
        | "toJSON" => native(Arguments::Read, Returned::String),
        "json" | "text" | "arrayBuffer" => native(Arguments::Read, Returned::Made),
        _ => return None,
    })
}

/// The members of the objects of the library that have no rule of their own in [`method`].
const OTHER_MEMBERS: &str = "\
abort aborted arrayBuffer body bodyUsed buffer byteLength byteOffset bytes cancel cause clone close decode \
description encode encodeInto encoding enqueue errors flags getAll getReader getSetCookie getTimezoneOffset \
getWriter global hash headers host hostname href isWellFormed lastIndex locked matchAll message method name ok \
origin password pathname port protocol read readable reason redirect releaseLock return search searchParams \
setTime signal source stack status statusText sticky stream subarray tee throw throwIfAborted toSpliced type \
union url username writable write";

/// Whether the function `name` of the runtime lists the values of the properties of its argument.
#[must_use]
pub fn lists_values(name: &str) -> bool {
    matches!(name, "valuesOf" | "shownOf")
}

/// Whether an object of the library may have the member `name`.
#[must_use]
pub fn is_library_member(name: &str) -> bool {
    method(name).is_some() || OTHER_MEMBERS.split_whitespace().any(|n| n == name)
}

/// Whether the global `name` always has the same value: a constant, or a function or class with a rule here.
#[must_use]
pub fn is_constant(name: &str) -> bool {
    let is_name = matches!(name, "undefined" | "NaN" | "Infinity" | "Math" | "JSON" | "Date" | "performance");
    is_name || function(name) != OPAQUE || constructor(name) != OPAQUE
}

/// Whether the member `name` of an object of the library, with the rule `rule`, changes the object.
#[must_use]
pub fn changes_receiver(name: &str, rule: Native) -> bool {
    let by_name = matches!(
        name,
        "pop" | "shift" | "delete" | "clear" | "next" | "exec" | "test" | "json" | "text" | "arrayBuffer" | "formData"
    );
    by_name || rule.arguments == Arguments::Receiver || rule.result == Returned::Receiver
}

/// Whether a function of the runtime with the rule `rule`, called without a receiver, changes its first argument.
#[must_use]
pub fn changes_first(rule: Native) -> bool {
    matches!(rule.arguments, Arguments::Receiver | Arguments::FirstHolds)
}

/// The global function `name`, called without `new`.
#[must_use]
pub fn function(name: &str) -> Native {
    use Arguments::{Read, Receiver};
    match name {
        // Of the module of the error classes: the runtime writes a stack trace in the error, calls none of its
        // methods and keeps nothing of it.
        "captureStack" => native(Receiver, Returned::Scalar),
        "Number" | "Boolean" | "parseInt" | "parseFloat" | "isNaN" | "isFinite" | "BigInt" | "Symbol" => {
            native(Read, Returned::Scalar)
        }
        "String" | "encodeURIComponent" | "decodeURIComponent" | "encodeURI" | "decodeURI" | "btoa" | "atob"
        | "stackOf" => native(Read, Returned::String),
        "structuredClone" => native(Read, Returned::Made),
        "clearTimeout" | "clearInterval" => REPORTS,
        _ => core_function(name),
    }
}

/// It puts its second argument, or what that one holds, in the first.
const PUT_INTO: Native = native(Arguments::FirstHolds, Returned::Scalar);

/// The function `name` of a `native.ts` of `std/`.
fn core_function(name: &str) -> Native {
    if matches!(name, "flatInto" | "putAt") {
        return PUT_INTO;
    }
    if matches!(name, "setFrozen" | "firstPlaces") {
        return native(Arguments::Receiver, Returned::Scalar);
    }
    if name == "mathRandom" {
        return REPORTS;
    }
    if lists_values(name) {
        return native(Arguments::ResultHolds, Returned::Fresh);
    }
    let result = match name {
        _ if name.starts_with("math") || name.starts_with("numberParse") => Returned::Scalar,
        _ if name.starts_with("numberTo") || name == "bigintToString" => Returned::String,
        "bigintToNumber" => Returned::Scalar,
        _ if name.starts_with("bigint") => Returned::Fresh,
        "integer" | "lengthOf" | "textClass" | "textWidth" | "wholeOf" | "pointOf" | "numberOf" | "isArrayValue"
        | "isFrozenValue" | "isList" | "toNumber" | "stringCharCodeAt" | "stringCodePointAt" | "stringEndsWith"
        | "stringIndexOf" | "stringIsWellFormed" | "stringLastIndexOf" | "stringLength" | "stringStartsWith" => {
            Returned::Scalar
        }
        "stringCharAt"
        | "stringFromCodePoint"
        | "stringPad"
        | "stringRepeat"
        | "stringReplace"
        | "stringSlice"
        | "stringJoin"
        | "stringSubstring"
        | "textOf"
        | "textFold"
        | "textTitle"
        | "textUnescape"
        | "stringNormalize"
        | "stringToLocaleCase"
        | "stringToLowerCase"
        | "stringToUpperCase"
        | "stringToWellFormed"
        | "stringTrim"
        | "stringUriDecode"
        | "stringUriEncode" => Returned::String,
        "stringSplit" | "textSegments" | "keysOf" => Returned::Made,
        "listWith" => Returned::Fresh,
        "elementAt" => Returned::ArgumentElement,
        "localeChecked" | "retyped" => Returned::Argument,
        _ => return OPAQUE,
    };
    native(Arguments::Read, result)
}

/// The member `name` of the global object `object`: `Math.max`, `Object.keys`.
#[must_use]
pub fn static_member(object: &str, name: &str) -> Native {
    use Arguments::{Read, Result, ResultHolds};
    match (object, name) {
        ("console", _) | ("Math", "random") | ("Date" | "performance", "now") => REPORTS,
        ("Math" | "Number" | "Atomics", _) | ("Array", "isArray") | ("Object", "is" | "isFrozen") => {
            native(Read, Returned::Scalar)
        }
        ("JSON", "stringify") | ("String", _) => native(Read, Returned::String),
        ("JSON", "parse") | ("Object", "keys") | ("Response", "json" | "redirect") => native(Read, Returned::Made),
        ("Object", "values" | "entries" | "fromEntries") | ("Promise", "all" | "allSettled" | "race" | "any") => {
            native(ResultHolds, Returned::Made)
        }
        ("Object", "freeze") => native(Read, Returned::Argument),
        ("Array", "from") => {
            Native { callback: Some(Callback::ArgumentElementToResult), ..native(ResultHolds, Returned::Fresh) }
        }
        ("Array", "of") | ("Promise", "resolve" | "reject") => native(Result, Returned::Fresh),
        _ => OPAQUE,
    }
}

/// `new name(…)` of a class of the language core or of the web standards.
#[must_use]
pub fn constructor(name: &str) -> Native {
    use Arguments::{Read, Result, ResultHolds};
    match name {
        "Promise" => with(Callback::Executor, Returned::Fresh),
        "Map" | "Set" | "WeakMap" | "WeakSet" => native(ResultHolds, Returned::Fresh),
        "Array" | "Error" | "TypeError" | "RangeError" | "SyntaxError" | "ReferenceError" | "EvalError"
        | "URIError" | "AggregateError" | "Response" | "Request" | "Object" => native(Result, Returned::Fresh),
        "Date" | "RegExp" | "URL" | "URLSearchParams" | "Headers" | "TextEncoder" | "TextDecoder" | "ArrayBuffer"
        | "Uint8Array" | "Int8Array" | "Uint16Array" | "Int16Array" | "Uint32Array" | "Int32Array" | "Float32Array"
        | "Float64Array" | "BigInt64Array" | "BigUint64Array" | "Uint8ClampedArray" | "Float16Array" | "FormData" => {
            native(Read, Returned::Made)
        }
        _ => OPAQUE,
    }
}

#[cfg(test)]
mod tests {
    use super::{OPAQUE, function};

    /// The names a `native.ts` declares.
    fn declared(text: &str) -> Vec<&str> {
        let names = text.lines().filter_map(|line| line.strip_prefix("export declare function "));
        names.filter_map(|line| line.split(['<', '(']).next()).collect()
    }

    #[test]
    fn every_native_function_of_the_library_has_a_rule() {
        let library = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../std");
        let modules = std::fs::read_dir(library).expect("the library").map(|entry| entry.expect("a module").path());
        let files = modules.map(|module| module.join("native.ts")).filter(|file| file.is_file());
        let texts: Vec<String> = files.map(|file| std::fs::read_to_string(file).expect("a file")).collect();
        let names: Vec<&str> = texts.iter().flat_map(|text| declared(text)).collect();
        assert!(names.contains(&"elementAt") && names.contains(&"textOf"), "{names:?}");
        let opaque: Vec<&&str> = names.iter().filter(|name| function(name) == OPAQUE).collect();
        assert!(opaque.is_empty(), "{opaque:?}");
    }
}
