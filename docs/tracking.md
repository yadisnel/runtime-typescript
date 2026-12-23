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

## 23-12-2026: `Date`, `JSON` and the iterables of `Promise` (019)

| Item | Result |
| --- | --- |
| Closed tasks | None of the main lane; the lanes have sections of their own |
| Tests | `json-stringify`, `json-replacer`, `map-nested`, `native-branches`, `promise-members` and `promise-iterables` in `crates/rtc-tests/std/`; the first forms of a literal in a branch in `crates/rtc-types/tests/numeric.rs` |
| Not checked | Linux, x86-64 and coverage |

`Promise.any` is written. 019 T022 stays open for the objects of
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
