# Code tracking

Each work cycle adds a section with its date. The section lists the tasks closed with their specification and task ids,
the tests added with their result, the coverage measured per crate and per `std/` module, and each defect found with
its fix. Sections are ordered from the newest cycle to the oldest. The cycles of earlier days are in
[docs/tracking/](tracking/), one file per day.

## 23-12-2026: the known templates of `format` (025)

| Item | Result |
| --- | --- |
| Closed tasks | 025 T008. The code of `format` and `formatTo` has the parts of a template that is a literal or a constant |
| Tests | `crates/rtc-lower/tests/templates.rs` says which functions the code calls; the program `format-known.ts`, run as native code on arm64 |
| Not checked | Linux, x86-64, coverage and the benchmark of SC-003 |

### Defects found and fixed in the cycle

- The write barrier stopped a program that kept `` `${text}` `` when `text` came from `split`. The analysis counts a
  template as a new string, and the code gave the same one, which was in the arena. A template whose only part is a text
  now goes through `rt_string_concat`, which copies the string when it is in another region. `strings-kept.ts` has the
  case.

## 23-12-2026: the automata of `re` (025)

| Item | Result |
| --- | --- |
| Closed tasks | 025 T009. `rt_std_text::dfa` makes the tables of a pattern and searches with them. Nothing calls it yet, because `re` and `Regex` belong to T004 and T005 |
| Tests | `crates/rt-std-text/tests/dfa.rs` compares 6000 generated patterns with the engine of `RegExp`, from each place of each text. A longer run of 394,000 patterns, outside the repository, gives the same matches |
| Not checked | Linux, x86-64, coverage and the benchmark of SC-002 |

### Defects found and fixed in the cycle

- `lint::regex-redos` accepted every pattern of `re` without lookaround or backreferences. One whose automaton is too
  large runs on the engine that goes back. The rule gives its warning for those patterns too.

## 23-12-2026: `format` of `rt:text` (025)

| Item | Result |
| --- | --- |
| Closed tasks | 025 T001. `format` and `formatTo` read their template when the call runs, and `rt check` compares one that is a literal or a constant with the arguments (`text::format-args`). T008 stays open: a literal template is not compiled to code of its own yet |
| Tests | The program `format.ts`, run as native code on arm64; `crates/rt-std-text/tests/format.rs`; the page of the code and `crates/rt-cli/tests/text_templates.rs` |
| Not checked | Linux, x86-64, coverage and the benchmark of SC-003 |

`format` does not take an array in this branch. `{:?}` shows an array inside an object as its text. Both wait for the
lists in object types of 009.

## 23-12-2026: Unicode, names, slugs, layout and HTML of `rt:text` (025)

| Item | Result |
| --- | --- |
| Closed tasks | 025 T006 and 010 T027. `StringBuilder`, `graphemes`, `graphemeCount`, `codePoints`, `words`, `displayWidth`, `normalize`, `unescapeHtml`, `levenshtein` and `similarity` are written; the tasks that name them have other symbols too and stay open |
| Tests | Five programs of `crates/rtc-tests/std/text/`, run as native code on arm64, and the tests of `rt-std-text`, which read the 2231 names of the HTML standard |
| Not checked | Linux, x86-64, coverage and the benchmarks |

### Defects found and fixed in the cycle

- The write barrier stopped a program that kept a string of `split`, or a name of `Object.keys`, after its list died:
  the string was in the arena of the request. The escape analysis did not know that a native function makes those
  strings in the same region as the list.

## 23-12-2026: the ordered structures of `rt:collections` (023)

| Item | Result |
| --- | --- |
| Closed tasks | 023 T009 and T015. `Vec`, `Deque`, `BinaryHeap` and `BitSet` are written, but their tasks stay open: an array is not an `Iterable` in this branch, so `Vec.from(array)` does not compile. The natural order takes primitives only, since `Comparable` is not written |
| Tests | Six programs, each with its output in Node (the one of `BitSet` with a model in Python, since the bits of a `number` are 32), run as native code on arm64. `Deque` and `BTreeMap` agree with an array over 10^5 random operations |
| Not checked | Linux, x86-64, coverage and the benchmark of SC-002 |

### Defects found and fixed in the cycle

- A generic function that is the default of a parameter did not compile. The lowering asked for the type of the function before its place gave it type arguments.
- A program that uses one generic class as `Box<number>` and as `Box<number | undefined>` did not compile when a
  method took or gave a `T[]`. The call goes on for the objects it can take and throws for the others (JD-039).

## 23-12-2026: modules of `std/` in TypeScript, and `rt:result` (006, 029)

| Item | Result |
| --- | --- |
| Closed tasks | 029 T006. T001 to T005 stay open: `Result.all`, the layout without allocation (FR-002) and the check of the inlined code (FR-003) are not done |
| Tests | Four programs of `rt:result` and three of the language, each with its output in Node, run as native code on arm64; one program of types against the official compiler; which values an object type admits; two constructs that are refused |
| Not checked | Linux, x86-64, coverage and the benchmark of SC-002 |

A module `rt:*` goes to native code as any other file of the program does. It can call the native functions its
`native.ts` declares.

`Result.all` needs the types that wait for a type parameter (`OkTypes<T>`) in the checker and in the lowering, which do
not have them.

### Defects found and fixed in the cycle

- A union of functions of different signatures kept nothing that told which one it held, and a call used the signature
  of the first. Such a union holds one function now, whose signature answers for all of them.
- The analysis admitted a string or an array where an object with a `name` is asked for.
  A program with two types for one generic class did not compile when both reached a call.
- Measuring how a generic type uses its parameter lost where its types came from. Inference then read their members
  and not their type arguments.
- Inference from a generic function left the type parameters of that function in the result.

## 22-12-2026: functions that wait (009)

| Item | Result |
| --- | --- |
| Closed tasks | 009 T014. T013 and T015 wait for the library of `Promise` (019 T022), whose `then` they order |
| Tests | Four programs of the corpus and their output in Node, in the interpreter and as native code on arm64; the pass on IR written by hand; a promise awaited from Rust |
| Not checked | The start of an executable whose entry module waits, which needs Linux; x86-64; coverage |

### Defects found and fixed in the cycle

- A promise was allocated beside the state of its function. A promise that outlived the task pointed into an arena that
  had ended. The analysis of 008 decides each place now.
- A microtask ran in whichever arena was current. It runs in that of its state, or not at all when it has ended.
- `return p` inside a `try` took the error of `p` as caught.
- The test of the layouts and that of the licenses expected what the program gave before the allocations followed the
  analysis and before it linked `rt-cldr` and `rt-regex`.

## 22-12-2026: messages, SMTP and S3 (050, 051)

| Item | Result |
| --- | --- |
| Closed tasks | 050 T003, 051 T005. The Rust part of 050 T002 and 051 T003 is done; the sockets, `std/mail/` and `std/storage/` are not |
| Tests | `rt-std-mail`, 27, and `rt-std-storage`, 29, green on macOS |
| Not checked | Coverage, Miri, Linux, Mailpit (050 T001) and MinIO (051 T001) |

A signature of DKIM is byte by byte that of RFC 8463 with both keys, and those of S3 are the six examples of its
reference, the form among them. The tests detect 61 changes made on purpose, 11 of them after a new case. The
targets `smtp_replies` and `s3_answers` ran for 46 seconds each without a failure.

The contract of `presignPut` had a `maxSize` that the signature of S3 cannot give. It is `size` now. The
limit is in `presignPost`.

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

009 T006, enums. When a program has no errors, the declaration of an enum becomes a constant with the object of its
members and the names of its numbers. A read of a constant member becomes its value. `E[n]` compares `n` with the
values. Four defects of the checker are fixed, with `enum-values` and `enums`: a member with a constant expression that
was no literal, such as `"a" + "b"`, had the type `number`; a `const` with a written type counted as constant; `E[n]`
was refused when one member of the enum had a text; numbers in constant templates were written as Rust writes them.

009 T006, tagged templates. The texts are a frozen array that each expression makes the first time it runs, kept in a
global of the module. `raw` is in the buffer of that array, after its last element, where the collector still finds it.
`String.raw` becomes a plain template with its texts as written when the library is linked. A template with an escape
that is no character, whose text is `undefined` in JavaScript, is still refused by the lowering.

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
