# Code tracking

Each work cycle adds a section with its date. The section lists the tasks closed with their specification and task ids,
the tests added with their result, the coverage measured per crate and per `std/` module, and each defect found with
its fix. Sections are ordered from the newest cycle to the oldest.

## 22-12-2026: the protocol of NATS (037)

| Item | Result |
| --- | --- |
| Closed tasks | None. The Rust part of T009 and T010 is done; the sockets and `std/nats/` are not |
| Tests | `rt-std-nats`, 27, green on macOS |
| Not checked | Coverage, Miri, Linux and any server of NATS |

The messages and the pair of keys of the tests are those of the documentation of NATS. The subject of a new consumer with
a filter and the error 10037 of a key without a value have no source in the tests, so a server has to confirm them. The
tests detect 24 changes made on purpose, one of them after a new case. The new target `nats_protocol` ran for 46 seconds
and 2,020,169 inputs without a failure.

## 22-12-2026: the protocol of Redis (037)

| Item | Result |
| --- | --- |
| Closed tasks | None. The Rust part of T011 and T012, and the RESP3 of T003 to T006, are done; the sockets and `std/redis/` are not |
| Tests | `rt-std-redis`, 24, green on macOS |
| Not checked | Coverage, Miri, Linux and any server of Redis or Valkey |

The examples of the protocol are those of its specification, and the slots are those of the documentation of Redis and
of the CRC of Python. The tests detect 23 of 25 changes made on purpose, two of them after a new test. Of the other two,
one only makes a search slower and one leaves an empty range that no slot finds. The new target `resp3` ran for 46
seconds and 903,805 inputs without a failure.

## 22-12-2026: certificates with ACME and the OCSP staple (032)

| Item | Result |
| --- | --- |
| Closed tasks | 032 T014. The protocol of T013 and the stapler of T015 are done; their connection to the server is not |
| Tests | `rt-std-net`, 38 new ones, green on macOS |
| Not checked | Coverage, Miri, Linux, Pebble (T012) and any public authority |

An authority of the tests checks the signature, the nonce, the URL and the account of each request, looks for the proof
and signs the certificate. A test makes it answer in 18 other ways, most of them failures. The tests detect 28 changes made on purpose; the limit of a long
wait had no test at first. The new target `acme_response` ran for 46 seconds and 20,628 inputs without a failure.

The contract named `zerossl` without a way to give the account of a customer that it asks for: `tls.ca_account` and
`tls.ca_account_key` are new.

## 22-12-2026: the native part of `rt:crypto` (046)

| Item | Result |
| --- | --- |
| Closed tasks | None. The Rust part of T004, T005 and T006 is done; the calls from `std/crypto/` are not |
| Tests | `rt-std-crypto`, `rt-crypto` and `rt-x509`, green on macOS |
| Not checked | Coverage, Miri, Linux, the throughput of SC-002 and the timing statistics of SC-003 on the server |

The vectors are those of Wycheproof. The files for XChaCha20-Poly1305 and for primality are new, from the same commit.
OpenSSL 4.1.0 accepts a new RSA key of each length (`openssl pkey -check`). Tests detect 19 of
20 changes made on purpose, four of them since they showed that a test was missing. The other change showed a line that
was not needed.

## 22-12-2026: the DNS resolver (032)

| Item | Result |
| --- | --- |
| Closed tasks | None. T010 is written and waits for its run on Linux; T011 waits for `tcp.connect` |
| Tests | `rt-std-net`, green on macOS; its test program `linux` only passes Clippy for x86-64 and arm64 |
| Not checked | Coverage, Miri and Linux |

A DNS server of the tests answers by UDP and TCP, sends false responses first, stays silent or fails. Ten changes made on
purpose to the resolver each fail a test, one of them by not ending; the limit of a name in a message had none at first. The attempts to connect are tested with a clock
that the test moves.

## 22-12-2026: the native part of `rt:fs` (031)

| Item | Result |
| --- | --- |
| Closed tasks | None: T007 and T008 are written and wait for their run on Linux |
| Tests | `rt-std-fs`, green on macOS; its test program `linux` only passes Clippy for x86-64 and arm64 |
| Not checked | Coverage, Miri and Linux, with `CachedFile` of the engine and the inotify of the machine |

A model of a file system with late events compared the paths that the watcher tells with the tree, over 1,999 generated
histories. It found three defects before the first commit. A folder renamed before its watch started was lost. A rename
into a folder that had just been listed gave its path twice. A folder that moved lost its content when its watch started
before the event of the move was read; the program now gets `overflow` in that case.

## 22-12-2026: base64, base32 and hexadecimal (027)

| Item | Result |
| --- | --- |
| Closed tasks | 027 T005 |
| Tests | `rt-std-encoding`, green on macOS, for arm64 and for x86-64 (SSE4.1 and AVX2, through Rosetta) |
| Not checked | Coverage, Miri and Linux |

Nine changes made on purpose to the vector and the portable code each failed a test. On the owner's Mac, with other work
on it, NEON encoded base64 at 14 GB/s and decoded it at 8 GB/s. The measurement of SC-002 is that of T009, on x86-64.

## 22-12-2026: the native part of `rt:json` (026)

| Item | Result |
| --- | --- |
| Closed tasks | 026 T005 |
| Tests | `rt-std-json`, green on macOS, for arm64 and for x86-64 (SSE2 and AVX2, through Rosetta) |
| Not checked | Coverage, Miri and Linux |

The 340 files of JSONTestSuite are in the tests. The reader and the writer gave the same as `JSON.parse` and
`JSON.stringify` of Node 24 on 60,000 generated texts, half of them damaged. On the owner's Mac, with other work on it,
the index of `twitter.json` was built at 2 to 3.5 GB/s and the whole text checked at 0.9 to 1.3 GB/s. The measurement
of SC-002 is that of T009, on x86-64.

## 22-12-2026: revoked certificates and the TLS 1.2 key limit (032)

| Item | Result |
| --- | --- |
| Closed tasks | 032 T020 |
| Tests | `rt-tls` and `rt-x509`, green on macOS |
| Not checked | Coverage, Miri and Linux |

Eleven protections of the change were removed one at a time. A test failed for each one; the time of the response in
the ticket of a resumed session had no test at first and has one now.

### Defects found and fixed in the cycle

- The fix log of `docs/origin.md` has the defects of `rt-tls` and `rt-x509`.
- The specification did not say what a client does with a certificate whose revocation nobody checked (D-071).

## 22-12-2026: habits and equivalents of other frameworks (016)

| Item | Result |
| --- | --- |
| Closed tasks | 016 T012, T013, T014 |
| Tests | `habits`, `equivalents`, `catalogue` and `commands` of `rt-cli`, `equivalents` of `rtc-diag`, `intersections` of `rtc-types`, green on macOS |
| Not checked | Coverage and Linux |

`catalogue/equivalents.toml` has 342 rows and every example compiles. The modules of `rt:` that do not exist yet are
declared in `crates/rtc-tests/std/`, which a test compares with 44 contracts.

### Defects found and fixed in the cycle

- The contracts of 16 specifications had types that 003 rejects (D-075).
- An intersection with a reference to a union took the reference for an object, so `Form` of `rt:ui` rejected its own
  children (007).
- `check-deps` took a member called `require` for the function of Node, so the declarations of `rt:config` and `rt:auth`
  failed the gate (001 FR-008).
- `text as keyof T` was TS2352, `Array.isArray` gave a union with readonly arrays the members that are no arrays, and an
  alias with a template literal type over its parameters was read once, as `string`, instead of at each use (007).


## 22-12-2026: time zones and cron schedules (028, 044)

| Item | Result |
| --- | --- |
| Closed tasks | 028 T002, 044 T021 |
| Tests | `rt-tz`, `rt-tzgen` and `rt-cron`, green on macOS |
| Not checked | Coverage, Miri and Linux |

`rt-tz` has the 598 names of the release 2026f of the IANA database. Outside the repository it was compared with the
`zdump` of that release: 395,022 instants from 1800 to 2450 without a difference. The tests of `rt-cron` compare
generated schedules with their definition, minute by minute, on seven nights when a clock changes.

### Defects found and fixed in the cycle

- The fix log of `docs/origin.md` has the defects of the three sources.

## 22-12-2026: BLAKE3, Argon2id and random bytes (046)

| Item | Result |
| --- | --- |
| Closed tasks | 046 T001 |
| Tests | `rt-blake3`, `rt-argon2` and `rt-random`, green on macOS |
| Not checked | Coverage, Miri and Linux; the SSE4.1 and AVX2 code on a real processor |

`rt-blake3` is compared with the reference implementation of its authors and with the official vectors, on the portable
path and on NEON. The SSE4.1 and AVX2 code compiles for Linux and gave the same hashes on the arm64 Mac with its
instructions emulated in Rust, outside the repository. `rt-argon2` gives the vector of RFC 9106 and the keys that
OpenSSL 4.1.0 derives in 80 cases.

### Defects found and fixed in the cycle

- `rt-random` and the engine read `/dev/urandom`, which a container may lack (fix log of `docs/origin.md`).

## 22-12-2026: TLS, certificates and roots (032)

| Item | Result |
| --- | --- |
| Closed tasks | 032 T001 |
| Tests | `rt-crypto`, `rt-x509`, `rt-tls`, `rt-roots` and `cargo xtask roots`, green on macOS |
| Not checked | Coverage, Miri and Linux |

Besides the official vectors, `rt-x509` was compared with `openssl verify` on 10,445 random chains, and `rt-tls` with
OpenSSL 3.6.3 in 92 handshakes, as client and as server. The 112 roots are those of the file that curl publishes, which
has one more, trusted only for email. With them `rt-tls` read the answers of nine public servers and refused the expired,
self-signed and misnamed certificates of badssl.com.

### Defects found and fixed in the cycle

- The fix log of `docs/origin.md` has the defects of the three copied crates; all of them exist in TeselaDB.

## 22-12-2026: copied and imported libraries (021, 027, 033)

| Item | Result |
| --- | --- |
| Closed tasks | 021 T001, 027 T001, 033 T001 |
| Tests | `rt-hash`, `rt-deflate`, `rt-brotli`, `rt-encoding-core`, `rt-compress` and `rt-http-proto`, green on macOS |
| Not checked | Coverage, Miri and Linux |

The decoders were compared with another implementation on generated and damaged data: `rt-brotli` with the original
`brotli` and with the C library of Node, `rt-encoding-core` with Python, and `rt-compress` with the C library of
Zstandard 1.5.7. `rt-http-proto` passes the 147 cases of h2spec 2.6.0 (built from its source for macOS, against a test
server outside the repository) and exchanged 7,000 messages with the clients of Node.

### Defects found and fixed in the cycle

- The fix log of `docs/origin.md` has one row for each defective file of the sources.
- `cargo xtask check-deps` took any path with the letters `std::fs` for a use of files, such as `zstd::fse`.

## 22-12-2026: linking and the executable (013)

| Item | Result |
| --- | --- |
| Closed tasks | 013 T001, T003, T004, T005, T007 and T008 |
| Written and not run | the tests of `crates/rtc-link/tests/linux.rs`, which start executables for musl and for glibc, print their manifest and compare two builds from different folders. They run only on Linux |
| Open in 013 | T002 needs `examples/hello` and the suite of `e2e/` (065); T006 lacks the configuration (039, 054), the end of a program whose initialization throws (005 T010) and its run on Linux; T009 and T014 lack their run on Linux; T011 needs two containers; T010, T012 and T013 |
| Tests | on macOS, natively: 25 unit tests of `rt-link` and 52 link tests for both machines, which make their own inputs and also change their bytes at random; the readers of `rt-object` and `rt-dwarf`; `rtc-link`; the part of `rt-runtime` before the cores start |
| Against `rust-lld` | a Rust program that uses threads and panics, for musl on both machines: the same functions and equivalent references, dynamic relocations and unwind tables |
| Whole executable | `rt build` links a small TypeScript program with `rt-start` and musl for both machines, with no needed library. A minimal program takes 1.8 MB on x86-64 and 1.7 MB on arm64 with `--strip` |
| Coverage | not measured |

### Defects found and fixed in the cycle

- 013 asked for an executable without dynamic section, but a static PIE needs one: `rcrt1.o` finds there the relocations
  it applies.
- The build id did not cover the manifest, so two builds that differed only in the version of the application had the
  same one.
- D-015 named only the notices of the engine; the executable also carries musl and the Rust library, whose licenses ask
  for their text. `--rt-licenses` has them.
- With the `main` of 013, which is not the one Rust writes, `SIGPIPE` ended the process and `std::env::args()` was empty
  with musl (D-066).
- `wild` 0.11.0 swaps the sizes of `R_AARCH64_GOTREL64` and `R_AARCH64_GOTREL32`, which `rt-link` does not copy.

## 22-12-2026: values and the ABI (010), memory and the collector (011)

| Item | Result |
| --- | --- |
| Closed tasks | 010 T002 to T010, T012 to T016 and T021; 011 T001 to T005, T007 to T009, T011, T013, T014, T017 and T018 |
| Open in 010 | T001 and T019 need generated programs (the layouts are tested with hand-written cases); T011 needs 019 and T018 needs 018; T017 needs the stack switch of 009 T019 for `rt_preempt_yield`; T020 |
| Open in 011 | the benchmarks and measurements of T006, T015, T016 and T019 and the cost of the arena check in T020; T010, whose test runs only on Linux; the 503 answer of T012, which needs 033; T021 |
| Tests | on macOS, natively: layouts, `bigint` against a reference engine, the 60 entry points with exceptions through hand-written frames, 7,010 calls of string methods against the reference engine, the ends of the process; the collector against a reference model under random sequences |
| Miri | the tests of `rt-gc` and those of `rt-abi` that `cargo xtask miri` names passed before T021, whose code has not run under Miri; Miri skips the frames in assembly |
| Not verified | nothing of the cycle has run on Linux, where the tests only build, for musl on both architectures; the x86-64 assembly has run nowhere |

### Defects found and fixed in the cycle

- 010 did not say where the presence bits of optional fields go. It had no entry points for `bigint`, nor one to catch
  an error.
- 010 gave the vtable pointer only to the classes that needed it, which moved the fields of their superclass; now every
  class of the inheritance tree has it.
- 011 said that the collector never reads arenas, which would free a heap object held only by a request (D-062).
- 011 released an arena in `on_task_end`, which does not know the arena of the task; `Arena::run` releases it.
- `rt_arena_violation` asked for allocation sites that the barrier does not have; its message names the two types.
- `rtc-analysis` gave 16 bytes to a union with a boxed member and one of 16 bytes, which takes 24.
- `rtc-lower` declared `rt_number_to_string` as a function that never throws; it throws `ERR_RADIX` and
  `ERR_OUT_OF_MEMORY`.
- `rt-jsnum` took U+0085 as white space, so `Number("\u00851")` was 1 instead of `NaN`.
- The declarations of a crate in the resolver corpus were ignored by git, so its test failed in a new checkout.

## 22-12-2026: the IR and the lowering (009)

| Item | Result |
| --- | --- |
| Closed tasks | 009 T001 to T004, T007, T008, T012 and T020 |
| Open in 009 | T005, T006 and T009 (in progress), T010, T011, T013 to T019, T021 to T023 |
| Tests | 36 programs in `crates/rtc-tests/lower`, each with its verified IR and, when it does not throw, the result of Node 24.14.0 |
| Coverage | not measured |

What still has no rule: `error.stack`, which has no function in the ABI of 010; `new AggregateError(errors)`, which
iterates its argument; a generic function used where a value goes; computed keys and accessors
of object literals; `for…of` over anything but an array; the methods of strings and of arrays other than `push`. The
lowering names each one with its place. The function that holds it has no IR.

Defects of the checker (007) found by the lowering and fixed with a corpus case that agrees with tsc 7.0.2:

- An assignment pattern, `[a] = ["x"]`, changed the type of `a` where it had to check the value; its defaults, targets
  with `!`, the heads of `for…of` that assign, and `++` on constants, readonly members and other types were not checked.
- `super` in a static member had the type of an object of the superclass. A missing member of `super` had no diagnostic.
- An arrow in a class field without an annotation had no type, so its calls were not checked.
- A call of a member with too few arguments was reported at the start of the call, not at the member.
- The read of a static through an object of the class lacked its own code, TS2576.

- `object` and `this` as types, and an interface or a class that names itself past a certain depth, had the type `error`
  with no diagnostic.
- A class field that takes its type from a call or a name had the type `error`.
- A compound assignment read the declared type of its target and not the narrowed one, and the initializer of a variable
  of a union type did not narrow it.
- A returned conditional was reported as a whole and not at the branch that does not fit.
- `T | { data: T }` gave `T` the whole of the union it was given, its member with `data` included.
- A member an abstract generic superclass declares was compared without its type arguments (TS2416).

- `extends Error` and `new Error` had the types of a built-in list that left out `code`, `stack` and
  `Error.stackTraceLimit`. The nine classes are now written in a TypeScript module that is checked with the program.
- `[...values]` was checked as an element and not as what it spreads.
- `this` had the type of the class and not its `this` type, so a method that returns `this` accepted another object of
  the class.
- An assignment to a property of a union type did not narrow the reads after it.
- The `this` parameter of a function type counted as an argument. The receiver of a call was not checked (TS2684).
- A property read through `!` was not taken for the property a condition narrowed.
- A function, a method, a getter or a field without a written type had the type `error` where it was read before its body
  was checked, with no diagnostic. Its body is now checked when its type is needed, in generic classes, private members,
  class expressions and object literals too. A body that needs its own type gives TS7023, or TS7022 at a variable.

Defect of the analysis (008) found and fixed: a static called through `this` was taken for one of the library, so the
function it calls was removed.

Array methods in the checker (T006): `lib.d.ts` now declares the members of `Array` and `ReadonlyArray`, so `map`,
`flatMap`, `reduce`, `reduceRight` and `flat` return their type instead of `error`, and each call keeps its type
arguments and its overload in the IR. A method of a union of arrays without a common signature is the one of an array
of any of their elements, as in tsc. The constraint of a method's type parameter now gets the type arguments of its
class (`S extends T` of `Array<string>` extends `string`). A callback that does not fit an optional parameter is reported
whole. Messages write `any` for the error type and put a function type of a union or an array in parentheses. A function
that needs its own result to say what is wrong in it (`return () => f().x`) gets TS7024 beside the other error.
Not fixed: `const { x } = f()` in that place gets TS2339 and lacks the TS7022 that tsc adds at the same name.

Predicates in the checker (T006), with the merge of `blocking`. `filter(isDog)` gave `(Cat | Dog)[]`: a type parameter
named only in a predicate was not inferred. A function that returns one boolean expression and writes no return type
now has the predicate that expression gives, as in tsc 5.5, so `filter((x) => x !== undefined)` drops `undefined`; methods
too. The constraint of a type parameter that names another (`S extends T`) is checked with the type argument of that
one. `x === undefined` of a type without `undefined` narrows to `never`. A `string` fits `String` again: the names of
Annex B were missing among its members. Messages show the name of a rest parameter and the pattern of a destructured one.

Spread tuples and keys of a union of literals in the checker (T006). `f(...pair)` got TS2556 and `["t", ...pair]` was no
tuple: a spread tuple now gives its elements one by one to a call, to a tuple and to `as const`, and a call with too few
or too many of them gets TS2554. A write at a position of a tuple was not checked at all, and a write through a key of
several names took a value that fits only one of them; both now ask for a value that fits every member the key may name.
`object["name"] = value` gets TS2540 for a readonly property. An object pattern reads a key of several names. A cast
from a union to a type that some of its members fit is no longer `strict::unchecked-cast`. Not fixed: a rest parameter
whose type is a tuple (`...pair: [string, string]`) takes any number of arguments
(`conformance/es6/restParameters/readonlyRestParameters`).

Exceptions and `unknown` (T010, still open for `using`). `throw`, `try`, `catch` and `finally` lower to unwind edges; the
statements of a `finally` are lowered once for each way out of the `try`, so the path without an error has no test of
its own. A value of type `unknown` is a union of what a value can be, and so `typeof`, `instanceof` and the comparisons
work on it. The instruction `checked_cast` gives an object as one of a class or throws `ERR_BAD_CAST`; `throw` uses it
for every value that is not a `new`. Defects fixed on the way: `instanceof RangeError` was false for the errors that the
runtime makes, which have type ids of their own (010 `contracts/layouts.md`); `instanceof` narrowed by the members of
the class, so two classes with the same members were one, and `instanceof TypeError` removed `Error` where it did not
hold; `strict::throw-non-error` looked only at literals and primitives, so a variable that holds an object went through;
003 FR-014 and 005 FR-002 gave the variable of `catch` the type `Error`, and the checker gives it `unknown`, like tsc.

009 T011 and 008 T009: each allocation goes where the escape analysis says. A function that runs in requests and outside
them has one version, since `rt_alloc_arena` takes the heap when there is no arena. The objects that the lowering adds
use `alloc_beside`, which puts them where the value they hold is. A program whose analysis is made wrong on purpose ends
with `rt: arena pointer stored in heap`. Defects fixed on the way: the caller makes the array of a rest parameter, and
the analysis placed it in the function that is called; the analysis did not see that a function expression that names
itself is held by its own closure; and the checker let what is known of a name outside a function declaration, a method
of a class or a field hold inside it, which refused correct programs and accepted wrong ones.

009 T009, the iterator protocol: `for…of`, spreads and array patterns over an object with `[Symbol.iterator]` call its
iterator. Whatever stops before the end closes it. The task stays open until the maps and the sets of 019 exist. Defects
fixed on the way: two object literals with functions of different types in a field had one shape, and a function was
called with the signature of the type that read it; the analysis did not see that a spread or an array pattern runs the
code of an iterator; after `x = value` with a value of a union type the checker kept what it knew of `x` before the
assignment; one caller that kept what a function makes sent it to the heap, where the function stored the arena objects
of the other callers; and the rest of an array pattern over an iterator had no type.

009 T009 and T006, collections written as generic classes and computed keys. A program with a map, its entries and a
`map` over an iterable stopped the process in code the lowering held for impossible. Objects whose fields have the same
layout share a shape, and the shape had the types of the first one only: the step `{ done: false, value }` was not found
where the first literal was `{ done: true, value: undefined }`. The shape has now the types of all its objects. A read
of an optional field that no object of the program has was impossible code too, so a loop over an iterator without
`return` stopped when it closed it. The analysis read only the first of the names a computed key may be, and did not
read the key of a call at all.

009 T006, checked `as`. A cast that narrows looks at the member of the union the value has, then at the class or the
shape of an object with the literals its properties ask for. When the value is none of them, the new entry point
`rt_cast_fail` throws `ERR_BAD_CAST` with the name of the type (JD-031). `true` out of a `boolean` was left out of the
question at first; `cast-kinds` found it.

009 T006, accessors of object literals. A getter and a setter of a literal are two function fields of its shape; a read
of the property calls the first, a write the second. `Object.keys` does not call the getter; `Object.values` and copies
do. A read of a property that has only a setter, or a write of one with only a getter through another type, throws
`ERR_BAD_CAST` (JD-030). A spread with an optional property after an accessor of its name is refused, because the
literal would have one of two shapes.

The programs showed five defects of the checker (007), fixed with `types/m1/literal-accessors` and
`types/m1/literal-keys`. A property with only a setter was not in the type of the literal. One with only a getter could
be written. A getter without a type did not take the one of its setter's parameter. A copy kept `readonly`, and an
optional property of a spread hid the one before it instead of giving the union of both. Repeated keys of accessors and
methods got no error (TS1118, TS1119, TS2300).

Types that name themselves, fixed with the merge of lane1. `function f() { return () => f(); }` got TS7023; what `f`
returns now has a type that names itself, as in tsc; members of classes and of literals do too. A function inside
the body that needs its own result gets TS7024, or TS7023 at the name of its variable or property
(`compiler/returnInfiniteIntersection`). `type Nested = Nested[]` unrolled eight times and ended in the error type; an
alias without type parameters that names itself is now a type of its own, as an interface is. The answers of the relation
cache found with a provisional body of a generic type are forgotten when the body changes. An array literal next to a
string in a union is reported whole, as tsc does.

Two defects these programs showed in other crates. The compiler ran out of stack in the lowering of
`interface Lazy { (): Lazy }`: a type inside itself is now held in an object (`crates/rtc-lower/src/recursive.rs`). The
escape analysis did not end with a function that gets itself as an argument, `visit(visit, 0)`: a call inside an
invocation of the same function now uses the nodes of that invocation.

Another one that is not fixed: `"data" in value` is refused for a `value` of an unconstrained type parameter that
`typeof value === "object"` narrowed, because the checker has no type for `T & object`.

## 13-12-2026: the type checker (007), agreement gate

| Item | Result |
| --- | --- |
| Closed tasks | none; the cycle works on 007 T023 |
| Open in 007 | T022 (the measurement on an idle Linux machine), T023 (the agreement gate) |
| Tests | 130 programs of the rt corpus, each with the errors of the official compiler at their positions; the strict suite of 003 with the `typeof this` form |
| Agreement | on the 2,993 selected conformance tests, programs rt accepts and the official compiler rejects went from 205 to 112, and programs with errors at other places from 637 to 592 (run 85); the rt corpus agrees on every program |
| Gates | `cargo xtask ci --quick` and `scripts/check-prose.sh` pass on macOS at each commit |

### Defects found and fixed in the cycle

- `symbol` and the global `Symbol` read as the error type, which relates to everything; a
  generic signature did not relate to a concrete one; a class value did not fit a type of construct signatures.
- `using` and `await using` bound no name; a class member keyed by a
  `const` holding a string, a number or a unique symbol had no name; a destructured `catch` binding bound nothing;
  `typeof a` ignored the narrowing where it is written.
- Errors the official compiler reports that rt did not know, now reported: TS1097, TS1098, TS1099, TS1051, TS1359,
  TS2661 and TS7008 for numeric keys; TS2300 for member kinds that cannot share a name and for names exported twice;
  TS2449 for a class read in its own computed names; TS2852, TS1547, TS1548, TS2741, TS2851, TS1493 and TS1494 for
  `using`; TS4113, TS4114 and TS4127 on computed names; TS2505 and TS2322 on generator return types; TS2415 for
  access clashes with a base class; TS2492, TS2700 and TS2488 in `catch`; TS2784 and TS2526 for `this` in accessors
  and constructors; TS2531 for `super` in a class that extends `null`; TS2339 and TS18030 for `#names`; TS2729 and
  TS7022 for field initializers; TS1355 for `as const`; TS7013, TS7020, TS2463 and TS2307 for `import()`; TS2304
  and TS2552 in `export type` lists and for `typeof default`.
- Errors rt reported where the official compiler does not: TS1166 for a field keyed by a name whose type is not a
  literal (the official compiler only asks it of other expressions).

## 12-12-2026: the type checker (007)

| Item | Result |
| --- | --- |
| Closed tasks | 007 T001 to T021, T024 |
| Open in 007 | T022 (the measurement on an idle Linux machine; the scenario and its example are in place), T023 (the agreement gate) |
| Tests | 102 programs of the rt corpus (`m0`, `m1`, `m3`) with the errors of the official compiler 7.0.2, each at the position and with the number the official compiler gives; the strict suite of 003 (every rejected program with its exact diagnostic, every fixed and accepted program with none); the typed IR over the corpus (a type for every expression, none of the error type in accepted programs); summaries, cached declarations and `tsc-agree` with their own tests |
| Agreement | on the 2,993 selected conformance tests, programs rt accepts and the official compiler rejects went from 962 to 205, and programs with errors at other places from 795 to 637 (run 63); the rt corpus agrees on every program; no conformance program takes more than five seconds |
| Coverage | `rtc-types` at 97.2 % of lines (8,449 of 8,690), 97.5 % of functions (1,195 of 1,226) and 95.0 % of branches (2,016 of 2,122) when T024 closed, measured with `cargo xtask coverage --min 95 --unit rtc-types`; measured again before 007 closes |
| Benchmarks | on a loaded laptop, a full check of `examples/modules-200` in about 40 ms against the 250 of SC-003 |
| Gates | `cargo xtask ci --quick` passes on macOS |

### Defects found and fixed in the cycle

- Found by the agreement runs 49 to 63, each checked against the official compiler and carried by a corpus program:
  interfaces declared twice did not merge, and method signatures repeated in one interface were not overloads; a
  call of overloads did not infer a generic overload's type parameters; type predicates (`x is T`, `asserts x`,
  `this is T`) were read as the error type; utility types and `keyof` over a type parameter were the error type, so
  generic functions returning them accepted anything; conditions held in a `const` (aliased conditions), discriminants
  of property paths and of `this`, `a || b` when true, and names destructured together did not narrow; narrowing
  inside a closure held even when the name was assigned after it; a `let` without a type or a value was the error
  type; enum members had no constant evaluation (TS18033, TS1061, TS2474); an import and a local declaration of one
  name were a duplicate where the official compiler merges them or reports TS2440; `export type` and `export * as
  ns` were not followed; comparisons widened literals before relating them; a function expression that never ends
  returned `void`, and one that may end without a value did not return `undefined`; `for…of` heads that destructure
  bound nothing; computed keys of object literals were not checked; object rest patterns had the error type.
- Errors the official compiler reports that rt did not know, now reported: TS2310, TS2456 and TS2313 for circular
  bases; TS2344 at calls; TS2493; TS2358; TS2365; TS2409; TS2465, TS2466 and TS2464 in computed member names;
  TS2729 for parameter properties and statics; TS1345; TS1362; TS2709; TS7009, TS2351 and TS2349 for `new` and
  tagged templates; TS2395 and TS2300 for duplicate declarations; TS2564 and TS2540 for private members.
- In `rtc-swc` (fix log of `docs/origin.md`), found by the 24-hour fuzz runs: the error for `void` read as a type name
  followed by space had an inverted span; `for (using` and `import defer` at the end of the file peeked past the last
  token (fixed in `peek` for every caller); a JSX terminal rescanned after a conflict marker met a debug assertion
  that an earlier refactor of this copy had introduced.
- In `rtc-resolve`, `MemoryProvider` resolved a path in time cubic in its depth, so the `module_resolution` fuzz
  target timed out; it is now a tree with a node per folder.
- In `rtc-types`: a recursive generic type grew without end at each instantiation (six conformance programs never
  finished), walking a recursive type for type parameters was exponential, and comparing two uses of one generic
  type could recurse without bound. A use of a generic type is now a reference expanded where needed, a walk visits
  each type once, and a comparison takes a generic met three times deep as related, as the official compiler
  does.
- Also in `rtc-types`: class names were not bound, so `new C()` was an unknown name; signatures named imported types
  before the imports were bound; the hoisting passes reported each error once per pass; a call reported every
  argument that did not fit where the official compiler reports the first; a `type::other` error lost its official
  number in `tsc-agree`.
- Found while writing programs for coverage (T024), each checked against the official compiler: a readonly array
  fitted an object type with `push`; a `<T>expr` cast was not checked; object setters were never checked; the
  default value of an annotated parameter was never checked; a destructured parameter lost its annotation; an enum
  member was not a type (`Color.Red`); a member of a string enum did not fit a union of its enum's members; an
  endless loop was not taken as leaving, so a function ending in one gave a false TS2366; `super` in a class without
  a base, a computed field name that is not a literal and `override` in a class without a base were not reported
  (TS2335, TS1166, TS4112); an object literal with an unknown property also reported the missing ones; a call with
  the wrong number of type arguments was not reported (TS2558); `let [a] = [1]` gave `a` the type
  `number | undefined`; a template literal type with literal holes was the error type; `infer` in a conditional type
  was the error type.
- Found by the agreement runs after these changes: TS2335 also fired where the base is not a class of the program
  and inside computed names; objects had no members of `Object.prototype`; the spelling distance of suggestions
  counted a substitution as one edit where the official compiler counts two; inference joined unrelated candidates
  in a union; a `yield` inside a decorator or `import()` was TS7057; an empty enum counted as numeric, so every `{}`
  read a number index as a string; a callback whose context ends in a rest parameter took the whole tuple for each
  parameter, both when its parameters were typed and when its signature was related to the context's.
- Messages now write a literal as its primitive where the target holds no literal, and union members in the official
  compiler's order (`tests/messages.rs`).
- In later rounds, property reads were never narrowed by a condition (`if (a.b) { a.b }`); a name
  imported with `import type` could be read as a value; `export type` exported a value; re-export cycles, `yield*`,
  calls through type parameters, overloads that fail by arity, `null` in arithmetic (TS18047 to TS18050),
  `exactOptionalPropertyTypes` (TS2412), TS2612, TS4104, TS2707 and TS2555 were missing or wrong; a loop reset the
  variables it assigns to their declared types; files named from the root (`/a.ts`) did not resolve; the spelling
  distance of suggestions counted a substitution as one edit.
- `alien_test` of the engine copy hung when the engine could not start, which held the T008 matrix for fourteen hours
  (fix log of `docs/origin.md`).

## 12-12-2026: parser and module graph (006)

| Item | Result |
| --- | --- |
| Closed tasks | 006 T001 to T016 and T019; 001 T027 |
| Open in 006 | T017 (24 hours of fuzzing on both architectures, with the final code), T018 (the measurement on an idle Linux machine) |
| Tests | 20,002 texts of `rtc-swc` (parse, recovered errors, comments, and the printed code, source map entries and scopes with four sets of options, the code checked again without a source map) equal to SWC's at `da79677` but for 276 listed divergences, with a test for each defect; 215 corpus files of `rtc-syntax` with its unit tests; 19 projects with 57 imports of `rtc-resolve` with the tests of each module; the official vectors of `rt-blake3`, and the tests `rt-json-core` and `rt-types` brought from TeselaDB |
| Fuzzing | `ts_parser` about 12 million inputs over several runs, `module_resolution` 300 seconds plus the 24-hour run in progress; every failure fixed and kept as a regression |
| Benchmarks | on a loaded laptop, 89 MB/s of parsing per core against the 50 of SC-002, and 56 ms for the graph of `examples/modules-200` with 8 threads against the 150 of SC-003 |
| Gates | `cargo xtask ci --quick` passes on macOS |
| Coverage | `rtc-syntax` 99.3 % lines, 100 % functions, 98.4 % branches; `rtc-resolve` 99.8 %, 100 %, 97.9 %; `rt-blake3` 98.8 %, 96.2 %, 100 %; `rt-json-core` 100 %; `rt-types` 99.1 %, 99.2 %, 100 %; `rtc-swc` 96.3 %, 97.0 %, 95.0 % |

### Defects found and fixed in the cycle

- In SWC (fix log of `docs/origin.md`, all present in SWC), a bad escape ended its string; an unclosed JSX element was
  reported at the end of the file; nested JSX type arguments doubled the parse time per level (94 s for 828 bytes); a
  tagged template rescanned into another token tripped an assertion; a high surrogate before a braced escape was a bad
  escape; the repeated regular expression flag depended on a hash map's order; a comment read again by a speculation
  was listed again.
- Also in SWC, found by fuzzing and by the coverage work: import attributes and import type options without a brace,
  a computed enum member without its bracket, a missing comma before the end of an enum, a type annotation on a
  JavaScript class field and `this` as a function or class name stopped the parser on a debug assertion and were
  misread in release builds; a constructor with an empty type parameter list gave no error; the generator stopped
  on `export v from "m"`, printed a negative literal of a built tree without the parentheses a unary minus takes, and
  wrote an astral name below ES2015 as a quoted pair of escapes; the lexer took an escape that cannot start a name at
  the start of one (`var \u0031`).
- The copy carried thirteen lint allowances, one of them on dead code; they went with the causes they hid.
- In rt's additions, errors past the nesting limit carried the span of a later place, which inverted a span after a
  speculation went back.
- In `rt-json-core`, copied from TeselaDB, the text `-0` was read as the integer 0.
- In `MemoryProvider`, a path holding `./` made a folder named `.`, and the walk of the entry points never ended.
- In `xtask`, libFuzzer reported a 216-second input as its slowest unit and passed; an input past 10 seconds now fails.
  `check-deps` took only `tests/fixtures` as fixtures.
- In the specifications, the resolution contract's asset rule overlapped the relative one; FR-007 left the npm note to
  the top 500 packages only; the syntax codes had no place for a file too large or not JSON.

## 11-12-2026: number formatting, parsing and strings (004)

| Item | Result |
| --- | --- |
| Closed tasks | 004 T010 to T013, T015, T016, T019 |
| Tests | `rt-abi`: 1,856 formatting and 750 parsing cases recorded with the pinned Node.js 24.24.0, 10^7 random doubles on Linux, 13 string cases and 20,000 random string pairs against a `Vec<u16>` model; `rt-jsnum`: 5,562 `BigInt` operations recorded with Node.js, the formatting and parsing tables, the tie defect; all green |
| Fuzzing | `num_parse` 4.1 million inputs and `string` 1.96 million inputs, one minute each, no failure |
| Gates | `cargo xtask ci --quick` passes on macOS |
| Coverage | `rt-abi` 98.3 % lines, 97.9 % functions, 96.6 % branches; `rt-jsnum` 97.5 %, 97.3 %, 96.6 % |

### Defects found and fixed in the cycle

- `Number::toString` in the number code copied from teseladb-js took the upper of two shortest digit strings at the
  same distance; ECMAScript takes the even one (`1394865425023536.25` printed `…536.3`, the reference engine writes
  `…536.2`). TeselaDB has the same defect (fix log of `docs/origin.md`).
- `toString(radix)` gave 51 results out of 1,856 that differ from V8's; it now follows V8's algorithm.
- `parseInt` with a radix other than 10 and the powers of two is an approximation the standard leaves to each
  engine. V8 folds 32-bit parts with one rounding on arm64 and two on x64; rt rounds once on both targets (JD-019).
- The 004 string contract could not locate a unit through an index of byte offsets only when a surrogate pair is
  split by the 64-unit mark; each entry now keeps the UTF-16 position too (FR-012, research R3).
- Research R1 described an own implementation of Ryū. It now names what the code uses: the shortest digits of
  `core::fmt` with the tie fixed.
- With 004 started, `check-pinned` asked for test262, which was not pinned; it is pinned at `022c08cb`.

## 11-12-2026: removal of the native stack and static musl (002)

| Item | Result |
| --- | --- |
| Closed tasks | 001 T016 to T018; 002 T003, T005 to T007, T009 to T021 |
| Tests | Linux arm64 workspace suite with io_uring: 1,377 passed, 0 failed after the fixes below; `static_musl` 4 of 4, `no_c_libraries` 3 of 3, `unwind_count_test` passed |
| Gates | `cargo xtask ci --quick` passes on macOS |

### Defect fixed: a disk write that never completed under epoll

With the epoll backend, which does disk I/O with Linux AIO, `file_io_test`'s `test1` hung in some runs: one direct
write accepted by `io_submit`, near 16 MB into the file, never completed, and the reactor polled at full CPU waiting for
it. The table counts the runs that hung out of the runs made on arm64 in Docker Desktop (Linux 6.x, EEVDF scheduler):

| Setting | Runs that hang |
| --- | --- |
| glibc, epoll, 2 GiB, files on overlayfs | 6 of 15 |
| glibc, epoll, 2 GiB, the same at commit `104d168`, before this cycle's epoll changes | 3 of 15 |
| musl, epoll, 2 GiB, overlayfs | 22 of 30 |
| musl, epoll, 2 GiB, `io_getevents` forced to the system call | 4 of 25 |
| glibc, epoll, reactors pinned (the default) | 8 of 40 |
| glibc, epoll, `thread-affinity = false` | 0 of 40 |
| glibc, epoll, `poll-aio = false` | 0 of 40 |
| musl, io_uring, 2 GiB | 0 of 15 |
| glibc, epoll, after the fix, defaults | 0 of 60 |

A hung reactor spent its time in user space (1,087 ticks against 9 in the kernel), polling the AIO ring; stopping the
process for half a second let the write complete in 3 of 4 hung runs. The pinned reactor never gave its CPU up while a
disk request was in flight, while the kernel task that completes the direct write needed that same CPU to run. The engine copied
Seastar's guard, which stops hot polling when `sched_wakeup_granularity_ns` is 15 ms or more, but that knob no longer
exists on Linux 6.6 and later and the engine took its absence for 0. A kernel without the knob now stops the hot polling
of disk I/O unless `--poll-aio=1` is given, and the reactor sleeps on the AIO eventfd; test
`defect_aio_hot_polling_starves_dio`.

### Test cases per engine program against TeselaDB (002 T004)

Counted in the sources of TeselaDB `a89358192` and of `crates/rt-engine` at this cycle's end: one case per `#[test]`,
`engine_test_case!` or `engine_thread_test_case!` in each program of `tests/`. Programs with their own `main`
(`harness = false`) count their cases inside that `main` and are not in these numbers.

| | Programs | Cases |
| --- | --- | --- |
| TeselaDB | 263 | 1,619 |
| rt | 226 | 1,303 |
| Same count in both | 217 | 1,179 |

The 46 programs of TeselaDB that rt does not have test what FR-003 removes:

| Removed with | Programs | Cases |
| --- | --- | --- |
| the RPC and LZ4 | 10 | 97 |
| TLS | 7 | 63 |
| DNS | 5 | 22 |
| the native stack, DPDK and virtio | 17 | 125 |
| scollectd | 2 | 11 |

Five programs of both trees differ by the cases that test removed code, or code that never compiled:

| Program | TeselaDB | rt | The missing cases test |
| --- | --- | --- | --- |
| `chunked_fifo_test` | 15 | 14 | a benchmark under `#[cfg(any())]`, never compiled in TeselaDB |
| `cov_httpc_server_test` | 3 | 1 | the HTTP client over TLS |
| `cov_net_types_test` | 27 | 22 | Ethernet addresses, the Internet checksum and the packet merger of the native stack |
| `cov_resource_test` | 8 | 7 | memory placement through hwloc |
| `httpd_test` | 69 | 68 | an HTTP connection over TLS with a broken wire |

rt has four programs of its own with 12 cases: `defect_deleter_chain_recursion` (2), `no_c_libraries` (3),
`static_musl` (4) and `websocket_accept_key_test` (3), plus `unwind_count_test`, which has its own `main`.

### Open: three test programs that ended without output once

Not explained. In the T008 matrix on arm64 with musl and linux-aio, `cov_posix_test`, `cov3_core_reactor_test` and
`cov_sched_io_test` failed without printing a result line, while the strict suite ran in another container of the same
machine; run again with the same libc and backend they passed 30 times in 30. `cargo xtask test` named the programs but
not how they ended, so it now prints the exit status or the signal of every step that fails, and the next occurrence
will say why.

### Coverage of xtask (003 T021)

`cargo xtask coverage --min 95 --unit xtask`: lines 98.28 %, functions 98.29 %, branches 97.33 %;
`strict_suite.rs` 99.3 %, 98.4 % and 95.9 %, `engine_compare.rs` 100 % in the three. The tests of the external
programs use scripts that behave as `rt`, `tsc`, `node`, `cargo`, `git` and `fetch-pinned.sh` do. They found two
defects of `engine-compare`: with a commit that does not exist the engine counted as staged, because `tar` takes an
empty input as an empty archive and the status of `git archive` was not read; and a benchmark that wrote no result
read the result of the benchmark before it, since every run writes the same file. `--unit` measured the crates the
unit calls as well, and failed for them; it now reports the unit alone.

### 003: rows that wait for later specifications

The strict suite has 45 accepted programs, 34 rejected codes with their diagnostics and rewrites, and every program
passes the pinned TypeScript 7.0.2; the outputs were recorded with it and Node.js 24.24.0. Three rows wait for
modules that later specifications build, so T008 and T011 stay open. The JSX row needs the types of `rt:ui` (042),
the client `import()` row needs the islands of 043, and the rewrites of `strict::dynamic-key` and
`strict::index-signature` use `HashMap` from `rt:collections`, whose types do not exist yet; a rewrite must compile
(SC-003).

### Defect fixed: a wakeup test that failed on a busy machine

`smp_cross_wakeups_test` runs 20,000 rounds in which three cores that sleep between messages wake each other, and it
failed in the T008 matrix (arm64, musl, io_uring) because the run took 40.3 s, over its 30 s bound. The rounds were not
lost: on an idle machine the slowest round of 200 runs took 5 ms and no run took over 2.2 s, and with 12 other busy
processes on the 12 CPUs of the Docker machine every backend took 26 to 52 s, its slowest round 102 ms. Other
containers shared that machine when the matrix ran. The bound measured the load of the machine, so it now applies to
each round, at 1 s, which a lost wakeup still exceeds; the idle and the loaded runs both pass.

### Handover under load and `submit_to` (002 T024, T030)

`handover_load` keeps 20 client threads at 1,000 requests per second in all while the old process hands its listeners
to the new one: three runs gave 1,027, 1,031 and 1,030 answers from the old process and 1,078, 1,073 and 1,073 from
the new one, 0 failed, at 1,009 requests per second (SC-004). `submit_to` ran on 12 cores, not 16: the Docker machine
of this Mac has 12 CPUs, and the engine starts no more cores than CPUs; the test takes 16 where the machine has them.

### Defects found and fixed in the cycle

- The output stream of a `TcpStream` batched its flushes, so `write_all` returned before its bytes reached the socket and
  the reactor sent them later from its flush poller; `sendfile` then ran with that send still pending, and the two
  waits for a writable socket broke each other (`BrokenPromise` with epoll and linux-aio, after about 3 MB). Since this
  change the stream of a `TcpStream` sends each flush at once, before `write_all` resolves.
- The allocation counters of threads that are not shards sat in 256 buckets chosen with `pthread_self() % 256`. That
  id is the address of the thread's descriptor, at the same offset in every thread's stack mapping, so every such
  thread took the same bucket and counted the others' allocations: `alloc_test`'s
  `test_foreign_function_use_glibc_malloc` failed on arm64 with musl and io_uring when another thread allocated between
  its two readings. Each thread now takes the next bucket on its first count.
- With two cores, a `/metrics` request served by a core where no metric had the queried label kept every series, so
  `metrics_tester` failed in 6 of 8 runs; every parameter not starting with `__` now filters by label. Its Python
  driver listened on a fixed port without waiting for the previous exporter, and skipped a case that needed an
  external Prometheus, which is removed.
- 002 FR-003 named globs that would have removed `net/packet.rs` and the IPv4 and IPv6 address types, which the POSIX
  stack uses, and removing the feature `tls` would have removed the WebSocket server, whose handshake now computes
  SHA-1 and base64 in Rust. FR-003 lists each removed file.
- 002 T007 asked for the `object` crate, which D-046 forbids, and a `FROM scratch` image, which a test inside Docker
  cannot start; the test reads the ELF headers itself.
- 001 T017 asked for Node.js and the TypeScript compiler in the image, which FR-014 leaves to 003.
- In the engine (fix log of `docs/origin.md`), a static musl build did not link, because three functions of the copy exist
  only with glibc: the `_Unwind_RaiseException` and `dl_iterate_phdr` overrides, `backtrace(3)` and
  `pthread_attr_setaffinity_np`.
- Two engine tests still checked collectd after its removal.
- `cargo xtask test` ran the Python drivers of Linux-only programs on macOS, where those programs are empty, and ran
  none of the shell tests of `scripts/tests/`.
- `scripts/test-linux.sh` gave every checkout the same build volume, so two worktrees shared one build directory.
- The engine never set `SO_REUSEPORT` on a listening socket: TeselaDB keeps it off everywhere, and the code that
  would use it had never run. It is now an option of each listener, which `rt-runtime` turns on.
- A program that ran the engine without its allocator failed later with `free(): invalid pointer`, when memory of
  one allocator reached the other; `Runtime::run` now refuses with code 70 and a message.
- Stopping a listener after a handover shut the socket down, which the successor shares. The engine now stops a
  listener of its own without touching the socket: it marks the receive side and wakes the pending wait in each
  backend (`abort_reader`). The io_uring backend accepts with a poll and `accept4`, as the others do, because an
  `IORING_OP_ACCEPT` left in the kernel would take a connection that nobody then serves.
- In the handover, the shards other than the main one could not take an inherited socket, so the error closed it;
  once the old process had ended, that was the socket's last reference, and the connections waiting in it were
  reset (one connection in four switches). Measured after the fix: 0 failed connections in 45 switches, 15 with
  each backend.
- A comment of `chunked_fifo_test` pointed at a benchmark that the copy no longer has.
- With musl the engine's exported `malloc` was also the `System` allocator that Rust's list of thread-local
  destructors uses, so the first destructor registered on a core aborted the process; the C family is now exported
  only with glibc, by `use_engine_allocator!`.
- With the engine's epoll backend, a message for a busy core waited for the rest of the task quota. The timer thread did not poll
  the eventfd of the other shards' requests, it blocked on the first quota tick before polling anything, and once it
  polled it raised a request that the reactor had already taken back.
- The engine's error of `io_setup` failing with `EAGAIN` compared the events asked for with the limit and left out the
  events other processes hold, so it read "1024 exceeds 65536".
- In `rt-runtime` the first step of `main` ran inside the engine's start, where the stall detector does not watch, so a
  long first step went unreported.
- `cargo xtask test` passed `--workspace` next to `-p`, so cargo built every crate; `test-linux.sh` computed the
  image hash with `git`, which fails inside a worktree mounted in the container.

## 11-12-2026: 001 foundation and the engine copy of 002

| Item | Result |
| --- | --- |
| Closed tasks | 001 T001 to T007, T009 to T015, T020 to T023, T025 and T026; 002 T001 |
| Tests | 72 of `xtask`, some of them running the real Clippy, rustfmt, shellcheck, Miri, libFuzzer, llvm-cov and specification scripts; 5 of `rt-names`; all green on macOS |
| Gates | `cargo xtask ci --quick` passes |

| Coverage | `xtask` 99.2 % lines, 100 % functions, 99.7 % branches; `rt-names` 100 % (`cargo xtask coverage --min 95`) |

### Defects found and fixed in the cycle

- 001 specification: Miri and branch coverage exist only on nightly (FR-010, FR-012); the suite gates could not pass
  before their owners existed (FR-020); the image of FR-014 listed LLVM, which 052 builds; Debian trixie ships Python
  3.13, not 3.12; `rustc` 1.98.0 reports LLVM 22.1.8 (D-052).
- `cargo xtask import` renamed any `[package]` line starting with `name`, such as `namespace`.
- `llvm-cov` counts each compiled copy of a function and a branch; coverage merges them by source position.
- The engine copy did not compile on macOS where its crate documentation sat below a `cfg` (D-056).
- In the engine (fix log of `docs/origin.md`), dropping a chain of deleters recursed once per link and, without
  optimization, overflowed an engine thread stack with no guard page, corrupting the heap. TeselaDB has the same
  defect, hidden by its `opt-level = 1`.
