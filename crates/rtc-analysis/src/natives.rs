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
    /// What it calls of the values it is given, now or later. The members that a function of the runtime calls by
    /// itself, as `toJSON`, are calls of their own.
    pub calls: Calls,
}

/// What a native function calls of the values it is given.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Calls {
    /// None of them.
    Nothing,
    /// The functions among its arguments, and no method of the others.
    Given,
    /// Any function or method.
    Anything,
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

impl Callback {
    /// Whether the argument at `position` is a function native code calls.
    pub(crate) fn takes(self, position: usize) -> bool {
        match self {
            Callback::ArgumentElementToResult => position == 1,
            Callback::Settled => position < 2,
            _ => position == 0,
        }
    }
}

const fn native(arguments: Arguments, result: Returned) -> Native {
    Native { arguments, result, callback: None, pure: true, calls: Calls::Anything }
}

const fn with(callback: Callback, result: Returned) -> Native {
    Native { callback: Some(callback), ..native(Arguments::Read, result) }
}

/// Native code nothing is known of.
pub const OPAQUE: Native = Native { pure: false, ..native(Arguments::Kept, Returned::Anything) };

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

/// The members of the objects of the library that have no rule of their own in [`method`]. The classes of the web and
/// the generators are modules of `std/`, as those of a program.
const OTHER_MEMBERS: &str = "\
buffer byteLength byteOffset cause description errors flags getTimezoneOffset global isWellFormed lastIndex matchAll \
message name setTime source stack sticky subarray toSpliced union";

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
        "String" | "encodeURIComponent" | "decodeURIComponent" | "encodeURI" | "decodeURI" | "btoa" | "atob" => {
            native(Read, Returned::String)
        }
        "stackOf" => Native { calls: Calls::Nothing, ..native(Read, Returned::String) },
        "structuredClone" => native(Read, Returned::Made),
        // The limit of the stacks is a variable of the runtime.
        "clearTimeout" | "clearInterval" | "errorStackLimit" | "errorSetStackLimit" => REPORTS,
        _ => core_function(name),
    }
}

/// It puts its second argument, or what that one holds, in the first.
const PUT_INTO: Native = native(Arguments::FirstHolds, Returned::Scalar);

/// It may keep its arguments, and calls none of their methods.
const KEEPS: Native = Native { calls: Calls::Nothing, ..native(Arguments::Kept, Returned::Scalar) };

/// The function of a `native.ts` that makes an object of its type argument with the values of a list.
pub const RECORD_OF: &str = "recordOf";
/// The function of `std/sync/native.ts` that makes the object of a union whose `key` is a name.
pub const BRANCH_OF: &str = "branchOf";

/// The operations of the native modules that change files, connections and the tables of the runtime, and keep nothing.
const REPORTING: [&str; 25] = [
    "consoleTime",
    "consoleWrite",
    "mathRandom",
    "dateNow",
    "timeNow",
    "timeMonotonic",
    "timerNew",
    "timerApart",
    "timerIsLive",
    "timerClear",
    "callNew",
    "callPutNumber",
    "callPutText",
    "callPutBytes",
    "callNow",
    "callCancel",
    "callFailed",
    "callNumber",
    "callEnd",
    "coreNext",
    "coreAsked",
    "logChange",
    "logWrite",
    "logFatal",
    "logDropped",
];

/// How many keys the function `name` of `std/collections/native.ts` takes, its first arguments. It reads their
/// properties, and those of the objects inside.
#[must_use]
pub fn keys_of(name: &str) -> usize {
    match name {
        "keyHash" => 1,
        "isSameKey" | "naturalOrder" => 2,
        _ => 0,
    }
}

/// The function `name` of a `native.ts` of `std/`.
fn core_function(name: &str) -> Native {
    match name {
        "flatInto" | "putAt" | "fulfilPromise" | "bytesShare" => PUT_INTO,
        // The first array gets the copies of what the second one holds.
        "cloneList" => native(Arguments::FirstHolds, Returned::Made),
        // Any task that waits for the promise may throw the error, and a task nobody waits for lives as long as the
        // core.
        "rejectPromise" | "detached" | "adoptPromise" | "forward" => Native { pure: false, ..KEEPS },
        // The function they are given calls the methods of the keys, which may keep their object.
        _ if keys_of(name) > 0 => {
            Native { pure: false, calls: Calls::Given, ..native(Arguments::Kept, Returned::Scalar) }
        }
        // A refinement of the program may keep the value that it checks.
        "isValid" | "issuesOf" => Native { pure: false, ..native(Arguments::Kept, Returned::Scalar) },
        "setFrozen" | "firstPlaces" => native(Arguments::Receiver, Returned::Scalar),
        _ if REPORTING.contains(&name) => REPORTS,
        "taskContext" | "taskContextSet" => Native { pure: false, ..native(Arguments::Read, Returned::Scalar) },
        "coreId" | "coreCount" | "coreKind" | "valueSize" => native(Arguments::Read, Returned::Scalar),
        "coreTake" => Native { pure: false, ..native(Arguments::FirstHolds, Returned::Made) },
        "callText" | "logOpen" | "programSetting" | "valueKey" => {
            Native { pure: false, ..native(Arguments::Read, Returned::String) }
        }
        "callTexts" => Native { pure: false, ..native(Arguments::Read, Returned::Made) },
        "timerWait" | "coreWait" | "terminalWait" | "reloadWait" | "testWait" | "callStart" | "callBytes"
        | "ffiWait" => Native { pure: false, ..native(Arguments::Read, Returned::Fresh) },
        // Random numbers, and a hash that changes between two calls.
        "cryptoRun" | "cryptoHasherUpdate" | "cryptoHasherDigest" => Native { calls: Calls::Nothing, ..REPORTS },
        // The shim of a crate works on a copy when the crate keeps something.
        _ if matches!(name, "cryptoHasherNew" | "ffiFinish") || name.starts_with(SHIMS) => {
            Native { pure: false, calls: Calls::Nothing, ..native(Arguments::Read, Returned::Fresh) }
        }
        // They call getters and `toJSON`, which may keep their object.
        "propertyOf" | "toJsonValue" => Native { pure: false, ..native(Arguments::Kept, Returned::ArgumentElement) },
        // The arrays they are given get objects of the heap. A symbol is in the heap, and so is what describes it.
        "jsonElement" | "jsonObject" | "jsonParse" | "symbolOf" => KEEPS,
        // The `then` of an object of the program runs later: such an object is in the heap from the start.
        // What goes to another core is a copy, and the list that comes back is the one that was given.
        "promiseOf" | "coreSend" => Native { pure: false, ..native(Arguments::Read, Returned::Argument) },
        "followersOf" => native(Arguments::Read, Returned::ArgumentElement),
        // The collector says when a target dies: what is given to a cell has to be in the heap, and what is read from
        // one may be another value later. The core keeps where the work of another thread puts its answer until it
        // ends.
        "weakCell" | "cryptoStart" => Native { pure: false, ..Native { result: Returned::Fresh, ..KEEPS } },
        "weakNotice" => Native { pure: false, ..native(Arguments::Kept, Returned::Fresh) },
        "weakValue" | "weakDeref" => {
            Native { pure: false, calls: Calls::Nothing, ..native(Arguments::Read, Returned::Anything) }
        }
        // A row holds the values of its cells, and the function that refuses one of them throws.
        "fromTexts" | "fromValues" | "madeOf" | "rowOf" => {
            Native { pure: false, ..native(Arguments::Kept, Returned::Argument) }
        }
        // What a decoder makes is new, and a refinement of the program may keep it.
        "decoded" | "decodedAs" => Native { pure: false, ..native(Arguments::Kept, Returned::Made) },
        // The parts go to a function of the library.
        "packed" => Native { pure: false, ..native(Arguments::Kept, Returned::Scalar) },
        "fieldKeys" | "requiredKeys" => native(Arguments::Read, Returned::Fresh),
        // The list has the values of the object.
        "fieldValues" => Native { pure: false, ..native(Arguments::ResultHolds, Returned::Fresh) },
        _ if name == "listOf"
            || name == "matchList"
            || name == RECORD_OF
            || name == BRANCH_OF
            || lists_values(name) =>
        {
            Native { calls: Calls::Nothing, ..native(Arguments::ResultHolds, Returned::Fresh) }
        }
        // A method of the program may keep the locales and the options.
        "localTextOf" => Native { pure: false, ..native(Arguments::Kept, Returned::String) },
        _ => reading_function(name),
    }
}

/// The start of the names of the shims of the crates of a program.
pub const SHIMS: &str = rt_names::NATIVE_PREFIX;

/// The functions of `std/num/native.ts` that are no function of the runtime.
const NUMBER_OPERATIONS: &str = "\
addOrNull addWrapping bigintLow bytesReversed fitting greatestOf leastOf mulOrNull mulWrapping nearest onesOf quotientOf \
remainderOf rotated subOrNull subWrapping wrapped zerosAfter zerosBefore";

/// The functions that make a string of what they read.
const TEXTS: &str = "\
comptimeRead \
jsonIndent regexEscape regexReplace regexSource rowFields schemaText stringCharAt stringFromCodePoint stringJoin \
stringNormalize stringPad \
stringRepeat stringReplace stringSlice stringSubstring stringToLocaleCase stringToLowerCase stringToUpperCase \
stringToWellFormed stringTrim stringUriDecode stringUriEncode textFold textOf textTitle textUnescape toJsonText";

/// The function of `std/lang/native.ts` that gives a value as the type a type guard said of it.
pub const TOLD: &str = "told";

/// The same for a function that only reads its arguments.
fn reading_function(name: &str) -> Native {
    let result = match name {
        _ if name.starts_with("math") || name.starts_with("numberParse") => Returned::Scalar,
        "dateOffset" | "dateParse" | "intlCompare" | "timeDuration" => Returned::Scalar,
        "timeName" | "zoneName" => Returned::String,
        _ if name.starts_with("zone") => Returned::Scalar,
        _ if NUMBER_OPERATIONS.split_whitespace().any(|operation| operation == name) => Returned::Scalar,
        "dateZoneName" | "decimalToString" | "intlAsk" | "intlDate" | "intlNumber" | "intlResolve" | "intlValues" => {
            Returned::String
        }
        _ if name.starts_with("decimal") => Returned::Scalar,
        _ if name.starts_with("numberTo") || name == "bigintToString" => Returned::String,
        _ if name.starts_with("bigint") => Returned::Fresh,
        "bytesNew" | "bytesGetBigint" => Returned::Fresh,
        "bytesOf" => Returned::ArgumentElement,
        "bytesOfList" => Returned::Argument,
        "bytesToBase64" | "bytesToEncoded" | "bytesToHex" | "bytesToText" => Returned::String,
        // The rest write in the bytes they are given, or give a number or a `bigint` of the heap.
        _ if name.starts_with("bytes") || name.starts_with("element") && name != "elementAt" => Returned::Scalar,
        "hashOf" | "hashJoin" | "hashSecret" | "integer" | "integerHash" | "lengthOf" | "listedLength"
        | "textClass" | "textIsWord" | "textWidth" | "wholeOf" | "pointOf" | "numberOf" | "isPromise"
        | "isArrayValue" | "isFrozenValue" | "isList" | "toNumber" | "stringCharCodeAt" | "stringCodePointAt"
        | "stringEndsWith" | "stringIndexOf" | "stringIsWellFormed" | "stringLastIndexOf" | "stringLength"
        | "stringStartsWith" | "regexTest" => Returned::Scalar,
        _ if TEXTS.split_whitespace().any(|function| function == name) => Returned::String,
        "stringSplit" | "textSegments" | "keysOf" | "fieldsOf" | "regexNames" => Returned::Made,
        "regexMatches" | "regexSplit" | "listWith" | "pendingPromise" => Returned::Fresh,
        "elementAt" | "listedAt" => Returned::ArgumentElement,
        "keyOf" | "localeChecked" | "retyped" | TOLD => Returned::Argument,
        _ if name.starts_with("jsonRead") || name == "fieldNames" => return json_function(name),
        _ => return web_function(name),
    };
    Native { calls: Calls::Nothing, ..native(Arguments::Read, result) }
}

/// The same for a function of `std/json/native.ts` that reads a text. Each one moves the reader it is given.
fn json_function(name: &str) -> Native {
    let result = match name {
        "fieldNames" | "jsonReadKey" | "jsonReadRaw" | "jsonReadText" | "jsonReadUnique" => Returned::String,
        "jsonReadPaths" => Returned::Made,
        _ => Returned::Scalar,
    };
    Native { calls: Calls::Nothing, pure: name == "fieldNames", ..native(Arguments::Read, result) }
}

/// The same for a function of `std/web/native.ts`, `std/cli/native.ts` or `std/test/native.ts`.
fn web_function(name: &str) -> Native {
    let result = match name {
        "encodingNumber" | "encodingSize" | "encodingUnits" | "fsModule" | "httpClientModule" | "lifecycleModule"
        | "mailModule" | "natsModule" | "netModule" | "redisModule" | "requestModule" | "socialModule"
        | "sqlModule" | "storageModule" | "telemetryModule" => Returned::Scalar,
        "urlOrigin" | "urlParse" | "urlSet" | "formText" | "requestPart" | "base64Read" | "base64Write"
        | "encodingName" | "encodingDecode" => Returned::String,
        "formPairs" | "formParts" | "urlPattern" | "urlPatternInput" | "requestHeaders" | "processArguments"
        | "processVariables" | "testTimers" => Returned::Made,
        "urlPlaces" => Returned::Fresh,
        // They change with the server or the process between two calls, or change it. They copy the texts that they
        // take.
        "requestTaken" | "requestHasBody" | "requestAnswer" | "requestFail" | "processExit" | "reloadCount"
        | "settingsTell" | "terminalColumns" | "terminalIs" | "terminalWrite" | "testClockPending"
        | "testClockStart" | "testClockStep" | "testClockStop" | "testSeed" | "testTime" | "encodingPut"
        | "compressionOpen" | "compressionFeed" | "compressionFinish" | "compressionTake" | "compressionClose" => {
            return Native { calls: Calls::Nothing, ..REPORTS };
        }
        "processFolder" | "settingsRead" | "terminalLine" | "testCovered" => {
            return Native { pure: false, calls: Calls::Nothing, ..native(Arguments::Read, Returned::String) };
        }
        _ => return OPAQUE,
    };
    // The server gives the body of a request once, the core the timers that a test left, and a decoder keeps the end of
    // a chunk for the next one.
    Native {
        calls: Calls::Nothing,
        pure: !matches!(name, "requestPart" | "testTimers" | "encodingDecode"),
        ..native(Arguments::Read, result)
    }
}

/// The member `name` of the global object `object`: `Math.max`, `Object.keys`.
#[must_use]
pub fn static_member(object: &str, name: &str) -> Native {
    use Arguments::{Read, Result, ResultHolds};
    match (object, name) {
        ("Math", "random") | ("Date" | "performance", "now") => REPORTS,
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
