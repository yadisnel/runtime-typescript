# Code tracking

Each work cycle adds a section with its date. It has the tasks closed with their specification and task ids, the tests
added with their result, the defects found with their fixes and the coverage measured per crate and per `std/` module. The
newest is first. The cycles of earlier days are in [docs/tracking/](tracking/), where 22-12-2026 has three
files: [the compiler](tracking/2026-12-22-compiler.md), [the libraries](tracking/2026-12-22-libraries.md) and
[the services](tracking/2026-12-22-services.md). The first ones of 23-12-2026 are
[there too](tracking/2026-12-23.md).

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
| Closed tasks | T001 to T008 and T010 to T012 of 023, T033 of 010 |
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
