//! The codes of type errors: each one names a family of the official compiler's error numbers, listed in
//! `contracts/type-codes.md`, which a test keeps equal to [`CODES`].

/// A code of the `type::` family.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Code {
    /// The code, `type::<name>`.
    pub name: &'static str,
    /// The official error numbers it corresponds to; empty for [`OTHER`], which takes any other,
    /// and for [`NOT_HASHABLE`], which only rt has.
    pub official: &'static [u32],
    /// What it means, as the contract says.
    pub meaning: &'static str,
}

/// `type::not-assignable`: A value of type A where B is expected.
pub const NOT_ASSIGNABLE: &str = "type::not-assignable";
/// `type::no-property`: The type has no such property.
pub const NO_PROPERTY: &str = "type::no-property";
/// `type::possibly-undefined`: The value may be `undefined`, or `null` and `undefined`.
pub const POSSIBLY_UNDEFINED: &str = "type::possibly-undefined";
/// `type::possibly-null`: The value may be `null`.
pub const POSSIBLY_NULL: &str = "type::possibly-null";
/// `type::not-callable`: The value is not a function.
pub const NOT_CALLABLE: &str = "type::not-callable";
/// `type::wrong-arity`: Wrong number of arguments.
pub const WRONG_ARITY: &str = "type::wrong-arity";
/// `type::no-overload`: No overload matches.
pub const NO_OVERLOAD: &str = "type::no-overload";
/// `type::excess-property`: Object literal has an unknown property.
pub const EXCESS_PROPERTY: &str = "type::excess-property";
/// `type::implicit-any`: A parameter, binding, member or return has no type.
pub const IMPLICIT_ANY: &str = "type::implicit-any";
/// `type::unassigned`: Used before being assigned.
pub const UNASSIGNED: &str = "type::unassigned";
/// `type::not-all-paths-return`: A path does not return.
pub const NOT_ALL_PATHS_RETURN: &str = "type::not-all-paths-return";
/// `type::readonly`: Assignment to a readonly member.
pub const READONLY: &str = "type::readonly";
/// `type::private`: Access to a private or protected member.
pub const PRIVATE: &str = "type::private";
/// `type::abstract`: Abstract class or member misuse.
pub const ABSTRACT: &str = "type::abstract";
/// `type::uninitialized`: A field with no initializer and no assignment in the constructor.
pub const UNINITIALIZED: &str = "type::uninitialized";
/// `type::override`: `override` missing or wrong.
pub const OVERRIDE: &str = "type::override";
/// `type::circular`: Circular type reference.
pub const CIRCULAR: &str = "type::circular";
/// `type::too-complex`: Union too large.
pub const TOO_COMPLEX: &str = "type::too-complex";
/// `type::unknown-name`: Name not found.
pub const UNKNOWN_NAME: &str = "type::unknown-name";
/// `type::duplicate`: Duplicate identifier or default export.
pub const DUPLICATE: &str = "type::duplicate";
/// `type::comparison`: Comparison that is always false.
pub const COMPARISON: &str = "type::comparison";
/// `type::fallthrough`: A `case` clause falls through to the next.
pub const FALLTHROUGH: &str = "type::fallthrough";
/// `type::await-non-promise`: `await` misuse.
pub const AWAIT_NON_PROMISE: &str = "type::await-non-promise";
/// `type::not-hashable`: A key whose type does not say when two are the same.
pub const NOT_HASHABLE: &str = "type::not-hashable";
/// `type::option-undefined`: An `Option` whose value could only be `undefined`.
pub const OPTION_UNDEFINED: &str = "type::option-undefined";
/// `core::not-sendable`: A value for another core that has no copy.
pub const NOT_SENDABLE: &str = "core::not-sendable";
/// `fn::not-serializable`: The input or the output of a server function has no form in JSON.
pub const FN_NOT_SERIALIZABLE: &str = "fn::not-serializable";
/// `route::unknown-href`: An address that no route of the program has.
pub const UNKNOWN_HREF: &str = "route::unknown-href";
/// `type::jsx`: Invalid JSX element or props.
pub const JSX: &str = "type::jsx";
/// `type::other`: The official message, for rare errors.
pub const OTHER: &str = "type::other";

/// Every code, in the order of the contract.
pub const CODES: &[Code] = &[
    Code {
        name: NOT_ASSIGNABLE,
        official: &[2322, 2345, 2741, 2739, 2740, 2420, 2416, 2430, 2820, 4104, 2412, 2418, 2375, 2379, 2559, 2684],
        meaning: "A value of type A where B is expected",
    },
    Code { name: NO_PROPERTY, official: &[2339, 2551, 2576], meaning: "The type has no such property" },
    Code {
        name: POSSIBLY_UNDEFINED,
        official: &[2532, 18048, 2533, 18049, 18050, 2722, 2723],
        meaning: "The value may be `undefined`, or `null` and `undefined`",
    },
    Code { name: POSSIBLY_NULL, official: &[2531, 18047, 18050, 2721], meaning: "The value may be `null`" },
    Code { name: NOT_CALLABLE, official: &[2349, 6234], meaning: "The value is not a function" },
    Code { name: WRONG_ARITY, official: &[2554, 2555], meaning: "Wrong number of arguments" },
    Code { name: NO_OVERLOAD, official: &[2769], meaning: "No overload matches" },
    Code { name: EXCESS_PROPERTY, official: &[2353], meaning: "Object literal has an unknown property" },
    Code {
        name: IMPLICIT_ANY,
        official: &[7006, 7005, 7031, 7008, 7010, 7019, 7032, 7057, 7015, 7033, 7034, 7039, 7053],
        meaning: "A parameter, binding, member or return has no type",
    },
    Code { name: UNASSIGNED, official: &[2454], meaning: "Used before being assigned" },
    Code { name: NOT_ALL_PATHS_RETURN, official: &[7030, 2366, 2355], meaning: "A path does not return" },
    Code { name: READONLY, official: &[2540, 2542], meaning: "Assignment to a readonly member" },
    Code { name: PRIVATE, official: &[2341, 18013, 2445, 2446], meaning: "Access to a private or protected member" },
    Code { name: ABSTRACT, official: &[2511, 2515], meaning: "Abstract class or member misuse" },
    Code {
        name: UNINITIALIZED,
        official: &[2564],
        meaning: "A field with no initializer and no assignment in the constructor",
    },
    Code { name: OVERRIDE, official: &[4114, 4113, 4115, 4112], meaning: "`override` missing or wrong" },
    Code { name: CIRCULAR, official: &[2456, 2502], meaning: "Circular type reference" },
    Code { name: TOO_COMPLEX, official: &[2590], meaning: "Union too large" },
    Code { name: UNKNOWN_NAME, official: &[2304, 2552, 2591, 2690, 2693, 2749], meaning: "Name not found" },
    Code {
        name: DUPLICATE,
        official: &[2300, 2451, 2323, 2393, 2528, 2717, 1117, 1118, 1119, 2567],
        meaning: "Duplicate identifier or default export",
    },
    Code { name: COMPARISON, official: &[2367, 2678], meaning: "Comparison that is always false" },
    Code { name: FALLTHROUGH, official: &[7029], meaning: "A `case` clause falls through to the next" },
    Code { name: AWAIT_NON_PROMISE, official: &[1308, 2801], meaning: "`await` misuse" },
    Code { name: JSX, official: &[2604, 2786, 2769], meaning: "Invalid JSX element or props" },
    Code {
        name: NOT_HASHABLE,
        official: &[],
        meaning: "A key of `HashMap` or `HashSet` whose type does not say when two are the same; an error of rt",
    },
    Code {
        name: OPTION_UNDEFINED,
        official: &[],
        meaning: "An `Option` of `rt:result` whose value could only be `undefined`; an error of rt",
    },
    Code { name: OTHER, official: &[], meaning: "The official message, for rare errors" },
];

/// The code that takes the official error `number`: the first whose list holds it, or [`OTHER`].
#[must_use]
pub fn for_official(number: u32) -> &'static str {
    CODES.iter().find(|code| code.official.contains(&number)).map_or(OTHER, |code| code.name)
}

/// `strict::array-property`, which the checker reports with the members that an interface inherits.
pub const ARRAY_PROPERTY: &str = "strict::array-property";

/// `strict::dynamic-key`, which the checker reports with the types it knows.
pub const DYNAMIC_KEY: &str = "strict::dynamic-key";

/// The code of a tag of `rt:sql` without its template.
pub const SQL_CONCATENATION: &str = "sql::concatenation";

/// The code of a parameter of a query between quotes.
pub const SQL_QUOTED_PARAMETER: &str = "sql::quoted-parameter";

/// The codes of the `strict::` family, one per rule of `contracts/strict-rules.md`.
pub const STRICT: &[&str] = &[
    "strict::add-property",
    "strict::annex-b",
    "strict::any",
    "strict::arguments",
    "strict::array-holes",
    ARRAY_PROPERTY,
    "strict::class-factory",
    "strict::class-value",
    "strict::concat-elements",
    "strict::decorator-shape",
    "strict::delete",
    "strict::detached-method",
    "strict::dynamic-import",
    DYNAMIC_KEY,
    "strict::eval",
    "strict::for-in",
    "strict::free-this",
    "strict::function-constant",
    "strict::function-constructor",
    "strict::generic-depth",
    crate::generic_members::GENERIC_MEMBER,
    "strict::global-object",
    "strict::global-write",
    "strict::index-signature",
    "strict::inherited-member",
    "strict::label",
    "strict::legacy-decorator",
    "strict::loose-equality",
    crate::method_writes::METHOD_WRITE,
    crate::missing_names::MISSING,
    "strict::module-value",
    "strict::namespace",
    "strict::object-assign",
    "strict::object-coercion",
    "strict::object-spread",
    "strict::opaque-type",
    "strict::prototype",
    "strict::proxy",
    "strict::require",
    "strict::shared-mutation",
    "strict::symbol",
    "strict::throw-non-error",
    "strict::top-level-await",
    "strict::tuple-as-array",
    "strict::tuple-size",
    "strict::unchecked-cast",
    "strict::unknown-escape",
    "strict::unknown-use",
    "strict::var",
    "strict::with",
];

/// The strict-mode codes the official compiler always reports as a type error of its own, with that error's number:
/// a use of an `unknown` value is its TS18046. A strict diagnostic the official compiler reports only in some cases
/// carries the number in its `official` field (`this` in a plain function without a `this` parameter, TS2683).
pub const STRICT_OFFICIAL: &[(&str, u32)] = &[("strict::unknown-use", 18046)];
