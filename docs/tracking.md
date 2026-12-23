# Code tracking

Each work cycle adds a section with its date. It has the tasks closed with their specification and task ids, the tests
added with their result, the defects found with their fixes and the coverage measured per crate and per `std/` module. The
newest is first. The cycles of earlier days are in [docs/tracking/](tracking/), where 22-12-2026 has three
files: [the compiler](tracking/2026-12-22-compiler.md), [the libraries](tracking/2026-12-22-libraries.md) and
[the services](tracking/2026-12-22-services.md). The first ones of 23-12-2026 are
[there too](tracking/2026-12-23.md), with those
of the [lowering](tracking/2026-12-23-lowering.md).

## 23-12-2026: the server of `fetch`, URLs and the memory of a request (014, 004, 005, 011)

| Item | Result |
| --- | --- |
| Closed tasks | 003 T011, 014 T002 and T003, 004 T009 and T017, 005 T005 and T019, 010 T041 and T048 |
| Tests | `url` programs of `crates/rtc-tests/std/`; `folded-texts` and `lists-of-local-objects` in `crates/rtc-tests/lower/`; `bigint-vectors` (1,855 rows of test262), `loops`, `edges` and `random-1` to `random-4` in `crates/rtc-tests/differential/numbers/`, in three builds; `error-classes`; `async-stacks` and `folded-halves` in `crates/rtc-tests/std/`; `what_a_request_makes_is_in_its_arena` in `rt-cli`; two in `rtc-analysis/tests/escape.rs` |
| Not checked | Linux, where the server accepts connections; x86-64, coverage and the scenarios of `bench/scenarios/m0/`. The code of 014 T001 and T004 to T008, 033 T010, T011, T019, T023 and T024, 011 T025 and 002 T037 is written and its tasks stay open until then |

The analysis looked for the `fetch` of the program in a module called `main.ts`, and `rt build` calls it `src/main.ts`:
no function was the one of a request, so every object of a request went to the heap.

A promise that failed made every method of the program one that unknown code calls, because the native function that
keeps the error was taken as one that calls its methods. A getter or a function of an object literal was also taken as a
member of a class with private members, of which no literal is a value.

A request that waits has 1,296 bytes in its arena now that its objects go there. The second block of an arena had 4 KiB,
so the request cost 5,761 bytes. It has 512 bytes now, and each block keeps at its start the link to the one before it
(D-081): the request costs 2,020 bytes, under the 2,048 of 009 SC-002.

The stack of an error had no line of an `async` function: its code is in a function that the compiler adds, and the stack
left that one out. It now has the line, and after it the functions that wait, marked `async`, as in Node.

A promise that a request rejects and nothing handles ends that request with a 500 when it had no answer yet (005 FR-015).
When the modules fail on several cores, the process prints the first error only (005 FR-014).

A connection reads its next requests while the ones before them run, so HTTP/2 answers each one when it is ready. A client
that does not read its answer loses the connection, or the stream in HTTP/2, after the idle time; before, the server
waited for ever. The limits of HTTP/2 against floods of frames and rapid resets are those of 033 FR-015, and its answers
go in the order of their priorities (RFC 9218), where before they went by the number of their stream.

A chunk line over its limit got 400 when it came whole and 431 when it came in pieces; it gets 431 in both now. The
fuzz targets `h1_request`, `h2_frames` and `hpack` ran for 60 seconds each without a failure.

`rt check` validated `[limits]`, `[gc]`, `[blocking]` and most of `[server]`, but the programs ignored them. The executable
carries what the project sets in `rt_program_settings` (012), and the cores, the heaps and the server start with it. A
request that has no answer after `limits.request_timeout`, 30 seconds by default, gets a 504.

`<`, `<=`, `>` and `>=` between two values of a union compared them as numbers: two texts of a `string | number` were in
no order. Two large `bigint` values of a `bigint | number` were equal. Each value is compared by its own type now
(`union-orders.ts`), and a `bigint` with a text as `BigInt(text)` reads it.

`[[redirects]]`, `[[rewrites]]`, `trailing_slash` and `base_path` work in the server before the program sees the request
(033 FR-013). A rewrite to another origin needs the HTTP client of 034, so the manifest refuses it.

A request with a compressed body gets a 415 (033 FR-016); before, the program took the compressed bytes as its text. The
parts of a form are read in `rt-std-web`, and wait for `FormData` (021) to reach the programs.

`HttpError` of `rt:http` is the answer to its request (033 FR-011). A development build shows the message and the stack
of the other errors, as a page or as a problem document (005 FR-016).

`parseCookie` and `serializeCookie` read and write cookies, and the class `Cookies` has those of a request with those that
its answer sets (033 FR-010). The `fetch` of a program gets a `Ctx` after the request, with its URL, its cookies and
the functions that make an answer. What `ctx.header` and the cookies add goes to the client without changing the
`Response`, which the program may give to other requests. `Ctx.of` makes one for a test without a server. A program that gave a `Headers` to `HttpError` did not compile: the class of the module and
the one of the web standards were two types.

`rt build --timings` also prints the time of the link. The programs of the micro-benchmarks (`bench/micro/`), the scenario
`rebuild` and the test of the static executable (`e2e/tests/static_binary.rs`) are written and have not run: they need
Linux.

`rt check` writes in `.rt/types/` the declarations of the modules of `rt:` that the official compiler reads (003 FR-025).
Each code of the strict subset has a program that is refused and its rewriting, and a test compares what `rt` prints for
them.

## 23-12-2026: `Intl` links to `std/lang` (019)

| Item | Result |
| --- | --- |
| Closed tasks | 019 T006 to T009, T016, T019, T022, T026, T028, T031, T035 to T037, T040 and T042 |
| Tests | `intl-dates`, `intl-numbers`, `intl-words`, `intl-segmenter`, `locale-texts`, `iterator-from`, `array-from-async` and `array-chains` in `crates/rtc-tests/std/`, with the output of Node; `is_word` in `rt-cldr`; `locales.rs` in `rtc-driver`; `in-iterable-views`, `recursive-lists` and `generic-narrowed-either` there too; `own-function-types` and `typeof-present` in `crates/rtc-tests/types/m1/`; `fusion.rs` in `rtc-analysis`; `defect_radix_rounding.rs` in `rt-jsnum` |
| Not checked | Linux, x86-64 and coverage; an executable that starts with its section `.rt_locales` |

`rt build` writes the data of the locales of `[i18n] locales` in the section `.rt_locales` when the program uses `Intl`
or a `toLocaleString`. A locale without data is an error of the build. The object `@lines` now holds the table of lines.

`xs.map(f).filter(g)` is one loop when the functions change nothing and one of them, at most, may throw
(`specs/008-analysis/contracts/inlining.md`). A test now checks that only a `native.ts` declares functions without a
body. It found one that nothing called.

`Number("0x…")` rounded after each digit, so a text with more than 53 bits could end one unit away. It rounds once.

The body of `const f = (n: number): number => …` read `f` without a type, so `const text: string = f(1)` was no error
inside it (`own-function-types.ts`). After a test for `null` and `undefined`, `typeof value === "number"` left nothing
of a type parameter, and the code of that branch was a trap (`typeof-present.ts`, `generic-narrowed-either.ts`).

`lists.concat(list)`, with an element of `lists`, adds the numbers of `list` where only lists belong. It is now
`strict::concat-elements`.

`Symbol.iterator in value` asked the object that shows a list as an `Iterable`, and said that it had none
(`in-iterable-views.ts`). The text of a list whose type names itself was a trap (`recursive-lists.ts`).

The checker took any `T` as a `NonNullable<T>`. It is now `T & {}`, as in TypeScript; `non-nullable-parameters.ts` has
the cases.

`Intl.Segmenter` splits by the rules of UAX #29. ICU also has dictionaries for Chinese, Japanese and Thai, which join
several signs in one word; rt gives each sign of those scripts on its own (JD-053).

## 23-12-2026: the symbols of `Symbol.for` (019)

`Symbol.for` and `Symbol.keyFor` compile (T021). The table of a core is in `std/lang/symbol_registry.ts`, which a program
has when it uses one of the two or a weak collection. `WeakMap`, `WeakSet`, `WeakRef` and `FinalizationRegistry` throw
`TypeError` for those symbols, with the messages of Node. `crates/rtc-tests/std/registered-symbols.ts` has the output of
Node. Linux, x86-64, Miri and the coverage are not checked.

## 23-12-2026: `rt:num` (022)

| Item | Result |
| --- | --- |
| Closed tasks | 022 T001 to T011 and T013, 010 T038 |
| Open tasks | 022 T012 needs `comptime` (015); T014 is the coverage; T015, `decimal.prototype.format`, needs `Intl.NumberFormat` (019) |
| Tests | The programs of `crates/rtc-tests/std/num/`, `bigint-comparisons` and `inherited-members`; `crates/rt-abi/tests/decimal.rs`; `native_integers` in `rtc-codegen-cranelift` reads the machine-independent code of the sums; `bigint-comparisons` and `numeric-orders` in the corpus of types, recorded with tsc |
| Measured | 300 000 random operations on decimals give what the `decimal` module of Python gives |
| Not checked | Linux, x86-64, Miri and coverage |

An `add` of two `i32` compiles to one instruction, and a test of its result for `null` to a branch on the overflow
flag. The cases of IBM for decimals were run and are not in the repository, since they have no license that allows it.

### Defects found and fixed in the cycle

- After `if (a === 0n) return`, the checker took `a` for a value of no type, and the code that followed ended the
  process.
- `<` between a `T extends number` and a `bigint` was an error of types.
- The test of an optional number for `null` built its tag before it compared it. It reads the tag that is there.
- A member of a value of type `Readonly<Uint8Array>` or `Readonly<Date>` ended the process: an object was admitted by a
  type only when its class declared `toLocaleString`, which each object inherits.

## 23-12-2026: the first blocks of an arena (011)

| Item | Result |
| --- | --- |
| Closed tasks | 011 T023 and T024 |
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

## 23-12-2026: the properties of functions, and symbols as weak keys (009, 019)

`f.name = value` in the scope that declares `f` compiles: the property is a variable of its own, and a call of a
property that holds a declared function is direct. `rt:num` (022) needs it for `i32.parse` and the rest.

A symbol is a key of `WeakMap` and `WeakSet` and a target of `WeakRef` and `FinalizationRegistry`, and `new WeakSet()`
compiles with no types. Those of `Symbol.for`, which those
classes refuse, came later in the day.

| What | Result |
| --- | --- |
| Tests | `crates/rtc-tests/std/function-properties.ts` and `weak-symbols.ts`, with the output of Node; the suites of `rtc-types`, `rtc-syntax` and `rtc-lower` |
| Not checked | Coverage, Miri, Linux and the whole suite of `rtc-codegen-cranelift` |

### Defects found and fixed in the cycle

- The checker gave no type to a property whose value is not a literal, as in `f.half = half` or `f.total = start`, so its
  uses were not checked. It now takes the type of the value.

## 23-12-2026: interfaces over arrays, and functions as an `object` (009, 003, 007)

| Item | Result |
| --- | --- |
| Closed tasks | None |
| Tests | `array-interfaces` and `functions-as-objects` in `crates/rtc-tests/std/` print what Node prints; `strict::array-property` has its cases in `crates/rtc-types/tests/strict.rs`, `strict/rejected/` and `catalogue/` |
| Not checked | Linux, x86-64, Miri and coverage |

`interface Row extends Array<string> {}` is the array type itself once the checker ends. One that adds a property is
`strict::array-property`, because a value of it could only be made with a cast.

### Defects found and fixed in the cycle

- A write at an index of such an interface, its methods and its elements did not compile.
- A function given where `object` is asked for did not compile. An `object` is now a union of an object and a function
  in the IR. What the library keeps for itself, the bytes of a buffer and the weak cells, has the type `Handle` and stays
  one pointer.
- The lowering read past the fields of a shape when an object of the frame and one of another shape met in a union.

## 23-12-2026: weak references (019, 011, 010)

| Item | Result |
| --- | --- |
| Closed tasks | 019 T013 and T014, 011 T022, 010 T035 |
| Tests | `crates/rt-gc/tests/weak.rs` and weak cells in the random model of `tests/model.rs`; `entry_points/weak.rs` in `rt-abi`; `weak-collections` and `weak-references` in `crates/rtc-tests/std/` print what Node prints; `27-weak-references` in `escape-soundness` |
| Not checked | Linux, x86-64, Miri and coverage |

A symbol is a key as an object is. The mark settles the cells in one pass, by a table of the
cells that wait for each key, which it looks at again each time it reads an object, so a chain of keys and values costs
the same in any order.

### Defects found and fixed in the cycle

- `const done: () => void = resolve` was an error, although a call may leave out the last parameters that take `void`
  (007).
- `new Map<Key, string>([[a, "x"], [b, "y"]])` did not compile when the keys were of several kinds: each pair kept a
  type of its own instead of the one of the iterable (009).

## 23-12-2026: modules that import each other and reads by index of an `ArrayLike` (007, 009)

| Item | Result |
| --- | --- |
| Closed tasks | None |
| Tests | `module-cycles`, `module-cycle-aliases`, `number-names` and `number-keys` in `crates/rtc-tests/types/m1/` have the errors of the official compiler; `class-cycles` in `lower/` and `array-like` in `std/` print what Node prints |
| Not checked | Linux, x86-64, Miri and coverage |

### Defects found and fixed in the cycle

- In modules that import each other, the first one read the classes and the aliases of the others before they had a type.
- `list[1]` and `list[i]` of an `ArrayLike<number>` that holds an array did not compile, nor did they on an object with
  places as properties. A write at an index of such a value still does not compile; `ArrayLike` is readonly.
- `list["1"]` and `{ 0: head }` were errors on a type with an index signature by number, which takes the text of a number.
- A key that is any other text gave TS7053 there; the official compiler gives TS7015.
- `["a"]` did not fit `{ 0: string }`, nor did a tuple.
- The `[]` of `list &&= []` had the type of the list, so that `(list &&= []).push(1)` was no error.

## 23-12-2026: numbers, plurals, lists, names and tags of `Intl` in the runtime (019)

| Item | Result |
| --- | --- |
| Closed tasks | None. T035 to T037 also need dates, collation, segments and the TypeScript side |
| Tests | `crates/rt-std-lang/tests/intl/` compares numbers, plurals, lists, relative times, names and the canonical form of tags with 31,300 results of Node 24.14; `research.md` of 019 says where rt differs and why |
| Not checked | Linux, x86-64, coverage and the names that no test asks for |

## 23-12-2026: symbols as values, `using` (019, 005, 010)

| Item | Result |
| --- | --- |
| Closed tasks | 019 T020 and T021; 005 T001, T002 and T003; 010 T034 |
| Tests | `symbol-values`, `symbol-keys`, `using-blocks` and `using-waits` in `crates/rtc-tests/std/` print what Node prints; `symbol-constants`, `instance-methods` and `using-members` in `crates/rtc-tests/types/m1/` have the errors of TypeScript 7.0.2; `symbol_values` and `the_error_of_a_disposal_keeps_the_one_it_takes_the_place_of` in `crates/rt-abi/tests/entry_points/` |
| Not checked | Linux, x86-64 and coverage |

A `symbol` is a type of the IR. The well-known ones never change, so they are in read-only memory and the collector does
not visit them, while the others are in the heap with the string that describes them. A symbol that only runs tell has
no rule on the left of `in`.

### Defects found and fixed in the cycle

- `Object.keys`, `Object.values`, `Object.entries` and `JSON.stringify` gave the properties whose key is a symbol.
- A constant that holds a symbol had the key of any other of the same name in another module. Imported with another name,
  it had a key that no type declares.
- `{ [KEY]: 5 }` did not compile when `KEY` holds a symbol of its own.
- A method `[Symbol.asyncDispose]` that gives a `Promise<number>` was taken by `await using`, which TypeScript refuses.

## 23-12-2026: members of a value of several kinds (019)

| Item | Result |
| --- | --- |
| Closed tasks | 019 T011, T018 and T046 |
| Tests | `text-members`, `math-functions`, `mixed-receivers`, `listed-interfaces`, `primitives-as-interfaces` and `members-of-primitives` in `crates/rtc-tests/std/` print what Node prints; `listed-tuples` has the difference JD-054; `members-of-values` and `interfaces-of-arrays` in `crates/rtc-tests/types/m1/` have the errors of TypeScript 7.0.2; `a_call_keeps_what_each_kind_of_receiver_runs` in `crates/rtc-types/tests/lang.rs`; `27-mixed-receivers` in `crates/rtc-tests/analysis/escape-soundness/` |
| Not checked | Linux, x86-64 and coverage |

### Defects found and fixed in the cycle

- `value.includes(x)` where `value` is a `string | string[]` or an object of the program did not compile, nor did a
  member of an array called through an interface.
- The read of `length` through an interface ended the program with a segmentation fault when the program had a class
  with a getter of that name and also gave the interface a list. The code called the getter on the list.
- A string or a number did not compile where an interface of members that it has is asked for, as `{ length: number }`.
- An object pattern such as `const { length } = "abc"` did not compile on an array or a string.
- A write of `length` through an interface did not compile when the program gave it a list.
- The primitive of an object whose type also admits a string made the compiler overflow its stack, as with
  `class Itself { valueOf(): Itself }`.
- The checker took any array where an interface asks for a method that arrays have, whatever the type of the method.
  It gave no error for `const users: { find(id: string): string } = words`.
- Two types with overloads were compared with the type parameters of each signature, which refuses an array of numbers
  where an interface that extends `Array<number | string>` is asked for. TypeScript takes any type for them.

## 23-12-2026: types that wait in generic bodies and `Result.all` (007, 029)

| Item | Result |
| --- | --- |
| Tests | `mapped-conditional` and `list-keys` in `crates/rtc-tests/types/m1/`, `waiting-types` and `cast-empty-list` in `crates/rtc-tests/lower/`, `result/all` in `crates/rtc-tests/std/` |
| Not checked | Linux, x86-64, coverage and a round of `tsc-agree` |

`Result.all` gives the values of a list or a tuple of results, or the first error. Writing it found three defects.

- A generic function with a conditional or a mapped type over its type parameter did not compile. Such a type is read
  again in the text of the program when its parameters are known, which takes the checker. The types now keep it
  (`waiting_reader.rs`) for the passes that come after.
- `T[K]` with `K` any key of a list `T` fitted every type. A list was then accepted for any mapped type over it. `T[K]`
  is now read as an element, the length or a method of the list.
- `[] as number[]` threw `ERR_BAD_CAST`. The cast asked the empty list what it was made as, when it had no type yet.

## 23-12-2026: the coverage of the diagnostics (016)

| Item | Result |
| --- | --- |
| Closed tasks | T011 of 016 |
| Coverage | `rtc-diag`: 98.9 % of the lines, 97.6 % of the functions and 96.5 % of the branches, on macOS arm64 |

The examples of `mockFetch` and `policy` that `rt explain --from` shows are now shorter, without what the compiler
infers.

## 23-12-2026: the generator of `Math.random` (019)

| Item | Result |
| --- | --- |
| Tests | `crates/rt-abi/tests/random_seed.rs`, with the first numbers of two seeds |
| Not checked | Linux, x86-64 and coverage |

`Math.random` used xorshift128+, while JD-013 and the contract of 019 say xoshiro256**. It uses now the generator of
`crates/rt-types/src/rng.rs`. `set_random_seed` of `rt-abi` fixes the numbers of a core, for `rt test --seed` (055).

## 23-12-2026: the count of the type arguments (007)

| Item | Result |
| --- | --- |
| Tests | `type-argument-counts` in `crates/rtc-tests/types/m1/`, whose errors are those of the official compiler |
| Not checked | Linux, x86-64, coverage and a round of `tsc-agree` |

`new Pair<string>("a", 1)` gives TS2558 when `Pair` has two type parameters. It had no error before. As in the official
compiler, that is the only error of its call, whose type is the one that the signature returns. A function among the
arguments of such a call also had `type::implicit-any` in its parameters.

## 23-12-2026: elements held by their type and the seed of the hashes (023)

| Item | Result |
| --- | --- |
| Closed tasks | T014 of 023 |
| Tests | `collections/specialization` in `crates/rtc-tests/std/` and `crates/rt-abi/tests/hash_seed.rs` |
| Not checked | Linux, x86-64 and coverage |

A program of the tests can now ask for a text of its code, with a line `// @has: `. The one of T014 found that `Deque`
kept each element in a union with `undefined`, against FR-004. It has two lists of `T` now, one for each end.

`set_hash_seed` of `rt-abi` fixes the secret of the hashes of a process. With 10^5 keys prepared for a known seed, a
search looks at more than 10 groups under that seed and at fewer than 2 under another one (SC-003). The table of
that test is a model in Rust of the one in `std/collections/`. T013 stays open for `--seed`, because
`rt test` does not exist yet (055 T006).

## 23-12-2026: `HashMap` and `HashSet` of `rt:collections` (023)

| Item | Result |
| --- | --- |
| Closed tasks | T001 to T008 and T010 to T012 of 023, T036 of 010 |
| Tests | `collections/hashmap`, `hashset`, `hashable`, `hashable-objects` and `comparable`, and `native-classes`, in `crates/rtc-tests/std/`; `crates/rtc-types/tests/hashable.rs`; `iterator-objects`, `generic-field-initializers` and `parameter-defaults-in-context` in `crates/rtc-tests/types/m1/`, whose errors are those of the official compiler |
| Not checked | Linux, x86-64, coverage, SC-002, SC-003 and a round of `tsc-agree` |

The table is in TypeScript, in `std/collections/structures/table.ts`, and `HashMap` agrees with a `Map` over 10^5
operations. `crates/rtc-lower/src/hashable.rs` makes the hash and the equality of a key from its declared type, and a
type that has none, such as an array or a class without `hash` and `equals`, is the new error `type::not-hashable`.
`crates/rtc-lower/src/comparable.rs` makes the natural order in the same way.

The methods that give something to walk now return `IteratorObject<T>`, in 023 and in 025, so their results have `map`,
`filter` and `toArray`.

These defects appeared while the programs of the tests were written. The programs named above cover them:

- A field without a type and with the value `new C<K>()` had the type of `C` with its own type parameters.
- The parameter of `(n = 0) => …` kept the `undefined` that its context allows.
- The analysis took a native number of 64 bits for a pointer, so it could merge the code for `i64` with the code for
  objects.
- A method of a generic class did not compile when the program had the class with other type arguments that are held in
  another way, as `Box<number>` and `Box<i64>`.
- The type of the groups of `re` was a second type, apart from an equal one that the program writes.

The programs of the catalogue and of the equivalents are now checked with `std/collections/` itself, which has every
symbol of the contract. The declarations in `crates/rtc-tests/std/collections/` stay to be compared with the contract.

A call of a method of an object looks at each class that the object can be of, and one generic class with many type
arguments counts once for each. A program with 24 types of key took 25 seconds in the tests, with a compiler built
without optimizations that compiles it for two processors. The tests have it in two programs, of 5 and 12 seconds.

## 23-12-2026: `re` and `Regex` of `rt:text` (025)

| Item | Result |
| --- | --- |
| Closed tasks | T002 to T005 of 025, T032 of 010 |
| Tests | `text/regex` and `text/limits` in `crates/rtc-tests/std/`, `crates/rt-std-text/tests/regex.rs`, `crates/rt-abi/tests/entry_points/regexes.rs`; `iterator-results` and `static-keys` in `crates/rtc-tests/types/m1/`, whose errors are those of the official compiler |
| Not checked | Linux, x86-64, coverage, the throughput of SC-002 and a round of `tsc-agree` |

`std/text/regex.ts` is in TypeScript and the runtime finds its matches. The compiler puts the tables of each template
of `re` in the program with the new instruction `bytesconst`.

The runtime functions of `rt:text` have their own contract, `api-rt-abi-text.md` of 010. These defects appeared while
the program of the tests was written, and each one has its case:

- `!step.done` left `step.value` as `any`, because the truth of a property did not look inside a type with type
  arguments. The comparison with `true` did.
- A static member read with its name between brackets, as in `Box["made"]`, was `any`. It accepted any use, and the
  call of a generic one had no code.
- The groups of a pattern were in alphabetical order. They are now in the order of the pattern, as in JavaScript.

## 23-12-2026: the types of the groups of `re` (025)

| Item | Result |
| --- | --- |
| Closed tasks | None. The tag and `Regex` belong to T004 and T005 |
| Tests | `crates/rtc-types/tests/pattern_groups.rs`, and a program in `crates/rt-cli/tests/text_templates.rs` |
| Not checked | Linux, x86-64, coverage and a round of `tsc-agree` |

`crates/rtc-types/src/pattern_groups.rs` gives the type argument of `re` from the names of its pattern. The reader of
regular expression literals also reads these templates. It says which groups take part in every match.

## 23-12-2026: `Template` of `rt:text` (025)

| Item | Result |
| --- | --- |
| Closed tasks | 025 T007 and T010 |
| Tests | `text/template` and `list-properties` in `crates/rtc-tests/std/`, lists and `u64` in `text/format`; `crates/rt-std-text/tests/template.rs`; the programs of `text::template-var` in `crates/rt-cli/tests/text_templates.rs` |
| Not checked | Linux, x86-64 and coverage |

`rt check` reads a template of `Template.compile` that is a literal or a constant. Each error is at its tag.
`Vars` has to be an object, which the contract did not say.

### Defects found and fixed in the cycle

- `Object.keys`, `Object.values` and `Object.entries` of a list seen as an `object` threw `ERR_BAD_CAST`, and so did
  `{:?}` of `format`.
- `format` and `StringBuilder.append` did not take a `u64`.
- `rt check` took a getter or a method of a class as a field that `{name}` of `format` can read. The program threw
  `ERR_FORMAT`.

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

## 23-12-2026: `ArrayBuffer`, the typed arrays and `DataView` (019)

| Item | Result |
| --- | --- |
| Closed tasks | 010 T032, 019 T029, T030, T032, T033 and T034. T031 also needs `Number.prototype.toLocaleString` (T016) |
| Tests | `typed-array-buffers`, `typed-array-elements`, `typed-array-members`, `typed-array-iterators`, `data-views` and `empty-lists-beside` print what Node prints; `uint8array-text` and `uint8array-set-text` have the cases of test262 |
| Not checked | Linux, x86-64, Miri and coverage |

`xs[i]` and `xs[i] = v` read and write the bytes without a call. An iterator that ended stays ended when its buffer grows,
as ECMA-262 says; the one of Node goes on.

### Defects found and fixed in the cycle

- The checker took a write through a readonly index signature, the read of a missing element in `xs[i] += 1`, an index
  signature in a class, `new WeakMap<string, number>()` and `new Uint8Array(["a"])`.
- `ArrayBuffer.isView` told nothing about its argument, because the file of its declaration does not see
  `ArrayBufferView`. `next().value` of the iterators of the library was `any`.
- `new Map<string>()` had lost its error (TS2743).
- `Array.from({ length: 2, 0: "a" })` lost the elements and their type.
- A generic static method called with an `unknown` type argument had no code, and a text could be freed while a
  template still used it.
- A literal with numbers as names given to a parameter `ArrayLike` did not compile, nor did an empty list in one branch of
  a conditional whose type is a list or something else.
