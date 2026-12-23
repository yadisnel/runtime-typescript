# Code tracking

Each work cycle adds a section with its date. The section lists the tasks closed with their specification and task ids,
the tests added with their result, the coverage measured per crate and per `std/` module, and each defect found with
its fix. Sections are ordered from the newest cycle to the oldest. The cycles of earlier days are in
[docs/tracking/](tracking/), one file per day. The first ones of 22-12-2026 are in two
files, [the compiler](tracking/2026-12-22-compiler.md) and [the libraries](tracking/2026-12-22-libraries.md).

## 23-12-2026: the first blocks of an arena (011)

| Item | Result |
| --- | --- |
| Closed tasks | 011 T022 and T023 |
| Tests | Three new ones in `crates/rt-gc/tests/arena.rs`, and `arena_memory.rs`: each of 50,000 arenas with 1 KiB of objects costs under 1.5 KiB |
| Not checked | Linux, x86-64, coverage, Miri and SC-004 |

An arena now starts with a block of 1 KiB and grows to blocks of 64 KiB (D-081). The table has the cost in nanoseconds of
an allocation of 48 bytes, with the start and the release of its arena in it: the median of 21 rounds and their range,
in two runs before the change and two after it.

| Bytes in the arena | Before | After |
| --- | --- | --- |
| 512 | 6.56 [5.99-7.04], 6.60 [5.89-7.14] | 5.59 [5.24-8.00], 6.00 [5.57-7.17] |
| 2,048 | 3.41 [3.03-3.85], 3.72 [3.53-4.04] | 3.41 [3.08-3.71], 3.46 [3.24-3.84] |
| 16,384 | 2.85 [2.62-3.60], 2.89 [2.56-3.15] | 2.20 [2.09-2.49], 2.29 [2.17-2.72] |
| 65,536 | 2.78 [2.61-3.00], 3.25 [2.65-3.57] | 3.09 [2.81-3.51], 2.81 [2.70-3.12] |
| 1,048,576 | 2.47 [2.34-3.13], 3.23 [2.89-3.61] | 3.21 [2.86-3.74], 2.69 [2.55-2.91] |
| 16,777,216 | 2.62 [2.46-3.28], 3.45 [3.09-3.93] | 2.94 [2.56-3.51], 2.82 [2.56-3.45] |

Measured with `cargo run --release -p rt-gc --example arenas` on macOS arm64, with other work keeping the load of the
machine between 14 and 19. Two runs of the same code differ by up to 32 %, so the table only rules out a large loss.

## 23-12-2026: the forms of FR-010 and iterators of unions (009, 007)

| Item | Result |
| --- | --- |
| Closed tasks | 009 T006 |
| Tests | `language-forms`, `tagged-members` and `union-iterables` in `crates/rtc-tests/std/` and `cast-literals` in `crates/rtc-tests/lower/`, whose expected output is the one of Node; `throws-absent-property`; `absent-properties` and `pattern-defaults` in `crates/rtc-tests/types/m1/`, with the errors of `tsc` |
| Not checked | Linux, x86-64 and coverage |

### Defects found and fixed in the cycle

- `values[Symbol.iterator]()` did not compile when `values` is a `number[] | Set<number> | Set<string>`.
- The checker refused `{ x, y = x }: { x?: number; y?: number }`, whose default may be `undefined`. TypeScript accepts it
  and leaves `undefined` in the type of `y`.
- The texts of a tagged template did not compile as the argument of a generic function, `strings.join` and
  `Object.isFrozen(strings)` among them.
- `[{}] as { n?: number }[]` threw `ERR_BAD_CAST`: the literal was made with its own type and then compared with the
  other one. It is now made with the type that `as` names, when it fits.
- `[{ n: 1 }, {}]` in a variable was refused where a `{ n?: number }[]` is asked for. The checker did not tell the
  property that the second literal lacks from one written as `undefined`.

## 23-12-2026: classes that extend the library, the primitive of an object and `new Array` (019, 009)

| Item | Result |
| --- | --- |
| Closed tasks | None |
| Tests | `library-bases`, `private-names`, `primitives`, `union-arrays` and `array-new` in `crates/rtc-tests/std/`, whose expected output is the one of Node; `each_private_name_is_met_inside_its_class` in `crates/rtc-syntax/tests/walk_mut.rs` |
| Not checked | Linux, x86-64 and coverage |

### Defects found and fixed in the cycle

- A class that extends `Map`, `Set`, `Date` or `Iterator` did not compile. One that extends `Array` or `Promise` still
  does not.
- A private member `#x` of a class and another `#x` of a class that extends it were one member: the second took the
  place of the first, and the checker refused an object of the derived class where one of the base is asked for.
- An object with `valueOf` or `[Symbol.toPrimitive]` did not compile in a template or a sum, nor did any object in an
  order, under a unary operator or in `Number(object)`. A `Date` in a template was one of them.
- `super.get(key)` in a class that extends `Map` called no function, because the call left out the type of `key`.
- `new Set(values)` in a class that overrides `add` did not call it.
- A member called on a value of the type `number[] | string[]` did not compile, although TypeScript takes it.
- The contract of 003 gives `new Array<T>(n).fill(v)` as the way to write an array of `n` values, and the rule
  `strict::array-holes` refused it. `new Array(a, b)` did not compile either.
- `strict::array-holes` missed a length that is a value of an enum, of a union with a number, of a type parameter or
  the only one of a spread array. A test expected `new Array(...sizes)` to pass, but it makes holes
  when `sizes` has only one number.
- After the merge of the overloads, `new Day(5)` threw `ERR_BAD_CAST` when `Day` extends `Date` without a constructor:
  the class kept the overloads of the declaration of the library.

## 23-12-2026: `Date`, `JSON` and the iterables of `Promise` (019)

| Item | Result |
| --- | --- |
| Closed tasks | None of the main lane; the lanes have sections of their own |
| Tests | `json-stringify`, `json-replacer`, `map-nested`, `native-branches`, `promise-members` and `promise-iterables` in `crates/rtc-tests/std/`; the first forms of a literal in a branch in `crates/rtc-types/tests/numeric.rs` |
| Not checked | Linux, x86-64 and coverage |

`Promise.any` is written, now that an array goes where an `Iterable` is asked for. 019 T022 stays open for the objects of
a program that have a `then`, which the lowering does not take as promises yet.

### Defects found and fixed in the cycle

- `JSON.stringify(undefined)` gave `undefined` where its type says `string`. It throws `ERR_JSON_NO_TEXT` (JD-048).
- An array or an object written as an argument of a function with overloads kept the type of its own elements instead of
  the one of the parameter.
- `Date.UTC(2026)` did not compile.
- `JSON.stringify` wrote `{}` for a `Date`.
- `Object.isFrozen` gave `true` for an object that lives in a frame.
- With `start` of type `i64`, `start < 0 ? 0 : start` was a `number`, so the operators beside it refused it.
- `Promise.all`, `Promise.allSettled`, `Promise.any` and `Promise.race` of a `Set` or of an iterator read the private
  fields of the object as if they were the promises.
- A program with a `Set` of promises of numbers and another of promises of strings did not compile, because any promise
  was taken as any other. Nor did one with `Vec<number>` and `Vec<number | undefined>` that called `extend` (JD-039).
- The text of an object with a `toString` of its own was `[object Object]` when its type did not tell, as in a parameter
  of type `object`, and `value.toString()` did not compile there.
- The literal `[5]` given to `concat` did not compile when an array of numbers was seen as one of a wider type.

## 23-12-2026: `Set`, functions as keys and iterators (019)

| Item | Result |
| --- | --- |
| Closed tasks | 019 T012. T013 also needs `WeakMap`, and T028 `flatMap` and `Iterator.from` |
| Tests | `sets`, `set-operations`, `function-keys`, `map-annotations` and `iterators` print what Node prints; `function-identity`, `never-values`, `empty-array-beside`, `optional-methods` and `generic-method-behind-interface` in the corpus of the lowering |
| Not checked | Linux, x86-64 and coverage |

Two functions are the same one when their code and their environment are. Each module made its own closure of a function
of another module that it read as a value, so the program now keeps one of each. JD-036 and JD-037 have the differences
from JavaScript.

### Defects found and fixed in the cycle

- `new Map()` in a declaration with its type gave a `Map<unknown, unknown>`, and the code that read it took another
  layout for it: a program that went over the map stopped with a segmentation fault. Where nothing tells its types, it is
  now `strict::any`.
- A method called on `list ?? []` was not compiled, nor was `list ??= []`.
- `return fail()`, with a function that never returns, was not compiled.
- `source.return?.()` called code that did not exist when the class of the object only declared the method.

## 22-12-2026: promises (019)

| Item | Result |
| --- | --- |
| Closed tasks | None, because 019 T022 also needs `Promise.any` |
| Tests | `promise-members` prints what Node prints, with its microtasks in the same order; `promise-reasons` covers JD-004 |
| Not checked | Linux, x86-64 and coverage |

`std/lang/promise.ts` has the constructor and every member but `any`, which makes an `AggregateError`: its constructor
takes an array as an `Iterable`, a conversion that the lowering does not have yet.

The checker has the official signatures of `Promise.all` and `Promise.allSettled`, and for them mapped types over arrays
and tuples (`crates/rtc-types/src/mapped_types.rs`), while the lowering takes rest parameters whose type is a tuple,
which `Promise.try` needs to pass to a function the arguments that follow it.

### Defects found and fixed in the cycle

- An object type matched the shape of another one whose function takes fewer types of arguments, as `Pair<string>` did
  for `Pair<number>`.
- An `async` function that returned a promise that is never fulfilled did not compile.
- A literal of a list or an object with an `await` inside stored its values without the barrier of the collector when the
  function went on, so the verifier refused the program.
- `f.apply(null)` for a function that needs arguments, and a write of `f.name` or `f.length`, passed or had another
  error than the one of tsc.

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
| Closed tasks | 025 T006 and 010 T031. `StringBuilder`, `graphemes`, `graphemeCount`, `codePoints`, `words`, `displayWidth`, `normalize`, `unescapeHtml`, `levenshtein` and `similarity` are written; the tasks that name them have other symbols too and stay open |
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

- A promise was allocated beside the state of its function, so one that outlived the task pointed into an arena that had
  ended. The analysis of 008 decides now.
- A microtask ran in whichever arena was current. It runs in that of its state, or not at all when it has ended.
- `return p` inside a `try` took the error of `p` as caught.
- The test of the layouts and that of the licenses expected what the program gave before the allocations followed the
  analysis and before it linked `rt-cldr` and `rt-regex`.

## 22-12-2026: SQLite inside (036)

| Item | Result |
| --- | --- |
| Closed tasks | none. 036 T001 is written and still needs its run on Linux with musl. The Rust part of T008 is done |
| Tests | `rt-sqlite`, 10, and `rt-std-sql`, 80, green on macOS |
| Not checked | Coverage and Linux with musl |

The amalgamation has the SHA3-256 of the download page. The 36 declarations were compared with `sqlite3.h`, and the tests
detect 15 changes made on purpose.

A test with eight threads that open the same new file found that SQLite answers `database is locked` without a wait when
two connections change a file to WAL. `sqlite::open` tries again until `busyTimeout` ends.

From `55838ff7` on, `cargo xtask check-pinned` failed: 036, 050 and 051 had started without their service images, which are
in `e2e/compose.yaml` now. Nobody has started the three databases yet.

## 22-12-2026: the protocols of PostgreSQL and MySQL (036)

| Item | Result |
| --- | --- |
| Closed tasks | 036 T011. The Rust part of T006, T007 and T010 is done; `std/postgres/`, `std/mysql/` and the fields that the compiler writes are not |
| Tests | `rt-std-sql`, 70, green on macOS |
| Not checked | Coverage, Miri, Linux and any real server (036 T003) |

The exchange of SCRAM-SHA-256 is that of RFC 7677, and the proofs of MySQL are those of the tests of
`go-sql-driver/mysql`. The bytes of `numeric` come from a second program, written in Python from the layout of
`numeric_send`. The tests detect 101 changes made on purpose, 13 of them after a new case. The targets `pg_backend_messages` and `mysql_packets` ran for 46 seconds each.

Two defects of the new code came out before its first commit. A list of PostgreSQL with no dimensions and bytes after them
was read as its first element. The fuzzer found that a row that came before `BindComplete` was given before the columns of
its query, with the input that is now in `fuzz/regressions/pg_backend_messages/`.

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

## 23-12-2026: strings that loops build (004 T018)

The first version made an append buffer for every loop that builds a string. With three appends of 10 bytes that cost four
times what the concatenations did. Now the loop concatenates until the string has 128 bytes and goes on in a buffer.

Nanoseconds per append of 10 bytes, by the length of the string at the end. Each figure is the median of nine runs, and
the smallest and the largest are in brackets:

| Buffer from | 30 B | 120 B | 250 B | 500 B | 1000 B | 2000 B |
| --- | --- | --- | --- | --- | --- | --- |
| the start | 70 [53-107] | 40 [33-50] | 30 [27-43] | 20 [20-30] | 21 [14-21] | 21 [14-29] |
| 64 B | 17 [13-23] | 23 [17-187] | 23 [20-33] | 17 [17-43] | 14 [7-43] | 14 [14-14] |
| 128 B | 17 [10-33] | 23 [20-47] | 23 [17-40] | 20 [17-30] | 14 [14-21] | 14 [7-29] |
| 256 B | 17 [13-30] | 30 [17-70] | 37 [27-257] | 23 [17-80] | 21 [14-214] | 14 [7-43] |
| 1024 B | 17 [13-23] | 23 [20-123] | 43 [23-60] | 47 [37-140] | 71 [57-479] | 57 [36-71] |
| never | 17 [13-30] | 23 [20-73] | 30 [23-157] | 40 [37-193] | 79 [57-136] | 179 [114-1129] |

Measured on macOS arm64 with the profile `fast` (a release without LTO), a warm-up run discarded and a process for each
length. The clock gives whole milliseconds, which is 3 to 7 ns per append, and other work kept the machine at a load of
about 20, so 64 and 128 cannot be told apart. Linux, x86_64 and an idle machine are not measured.

A loop that concatenates 10 bytes 7,150 times ended in `ERR_OUT_OF_MEMORY` in the test harness. The collector is not
at fault: those strings are in the arena, which is freed when the request ends, and their copies add up to 255 MiB of the
256 MiB that the harness gives.
