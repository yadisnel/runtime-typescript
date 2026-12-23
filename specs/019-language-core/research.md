# Research: 019 Language core

## R1. test262 as the oracle

- Decision: test262 (BSD-3-Clause) at a pinned commit, filtered to the subset.
- Reason: it is the conformance suite of ECMAScript and ECMA-402; agreement on it is the measurable form of story 1.
- Measured on 22-12-2026 at `022c08cb`: 4,439 of the 18,500 tests of these built-ins are kept (24 %). The criterion was
  80 % of all of them, which no strict subset reaches: 2,292 tests start with `Object.defineProperty`, 1,429 load
  `propertyHelper.js`, which reads property descriptors, and 381 call `Reflect.construct` through `isConstructor.js`.
  SC-002 now asks for every test that rt can express. The rewrite changes 32 tests, 0.7 % of those kept.
- 88 of the 462 members have no test kept, `console` and the timers among them, which are not in ECMAScript.

## R2. `regress` for regular expressions

- Decision: `regress`, imported as `rt-regex` (D-051).
- Reason: it implements ECMAScript regular expression syntax and semantics in Rust, including lookbehind, named
  groups, Unicode sets.

## R3. CLDR data generated per project

- Decision: `rt-cldrgen` writes the data of every locale once, in `crates/rt-cldr`, and `rt build` embeds the part of
  the locales of `[i18n] locales` with `Bundles::select` and `LocaleTables::select` (D-034, D-050).
- Reason: the data of every locale takes 18.5 MB, and that of one locale with what it inherits takes 0.7 MB.
- The bundles keep the paths of ICU's (`calendar/gregorian/dayNames/format/wide/1`), its aliases and its inheritance.
  Each equal part is stored once.
- `Granularity::Word` follows UAX #29. The words of `Intl.Segmenter` in Node come from the rules of ICU
  (`brkitr/rules/word.txt`) and its dictionaries for Chinese, Japanese, Thai, Lao, Khmer and Burmese; T037 adds both.

### Where `Intl` follows ICU and where it does not

ECMA-402 leaves the text to the implementation. `crates/rt-std-lang/src/intl/` follows the rules of ICU 78.2, and its
tests compare the parts of thousands of combinations of locale, options and value with those of Node 24.14. It differs
from Node in these cases, which the tests leave out:

- A plural rule sees every digit of the number. ICU sees the last 18, and for `1e21` it chooses the form of zero.
- Two ends of a range with the same text are written once with the sign of what is approximate, as ECMA-402 says. ICU
  compares the values, and writes `0–0` for `0` and `-0` without signs.
- What goes before the number has one order. ICU writes `% +1` alone and `+% 1-2` in a range, in Basque.
- The source of each part of a range is the end it comes from. ICU does not count the space that it puts next to the
  code of a currency, and marks the parts after it one character early.
- The aliases of languages are those of CLDR 48. V8 leaves `tw` and `bh` as they are, and has `nsl` for `sgn-NO`. It
  also makes a keyword of the variant `posix`, which UTS #35 keeps.
- `Intl.DisplayNames` names each variant of a language. ICU looks for all of them as one name and writes the codes when
  there are several. The name of `und` is the one of CLDR, `Unknown language`; ICU writes `root`.
- `Intl.DisplayNames` reads `gb` as `GB`, as ECMA-402 says. V8 looks for a region or a script with the case it has.
- The new moons and the terms of the sun of the calendars of China and Korea are computed with the series of Meeus, which
  ICU cuts shorter. 23 of the 5,022 months from 1899 to 2101 start on another day than in ICU. The leap month of 1987 is
  the 6, as in the published calendar, and ICU puts it after the 7.
- `buddhist`, `roc` and `japanese` count the days before 1582 as `gregory` does. ICU reads them in the Julian calendar.
- `iso8601` writes the names of its months and of its eras, which V8 leaves out. A pattern with `Y`, such as the long
  dates of other calendars in Galician, writes the year. V8 aborts with it.
- When a locale has no pattern for a set of fields, the nearest one gets one field more, as in ICU. Any other field that
  is missing is left out: `{ hour, second, fractionalSecondDigits }` in German writes no fraction.
- A year before the first of an Islamic calendar has the era `BH` of CLDR 48. ICU gives it a negative number.
- A range keeps the numbering system that is asked for. V8 forgets `latn` in a locale with other digits.
- A range of dates keeps all the fields that were asked for. ICU reads the first 50 pieces of a pattern, where each word
  and each sign is a piece, so in Polish `{ weekday, month, minute, second, dayPeriod }` loses the part of the day.
- An option follows the text of ECMA-402 where Node 24 departs from it. The vectors leave those cases out:
  - `roundingIncrement` without `maximumFractionDigits` makes the maximum equal to the minimum. Node throws.
  - `numberingSystem` and `calendar` are read in any case and in their canonical form (`islamicc`). A value that is not
    known keeps the `nu` or the `ca` of the locale, which Node forgets.
  - `resolvedOptions` keeps `roundingPriority` next to `stripIfInteger`, and `currencySign` with any `currencyDisplay`.
  - `resolvedOptions` of a date names the fields that were chosen. Node finds them in the letters of the pattern, those
    of its literal text too, and omits an era of one letter.
  - `hour12` and `hourCycle` win over the `hc` of the locale in every case, also when `toLocaleString` adds the hour.
  - A key of the locale that an option replaces leaves the locale of the result. Node keeps `kf` and `kn` in a collator,
    and puts in it a `collation` that came from the options.
  - `resolvedOptions().collation` is the name in the locale (`pinyin` in `zh-u-co-pinyin`). Node says `default` for the
    usual collation of a language.
- The locales are the same for every constructor. Node has a list for each: `es-MX` compares as `es` there, and
  `PluralRules` turns `ar-EG` into `ar`. Node has no texts for `ku-IQ`, and rt has those of `lag`, `lkt`, `mgo` and `za`.
- A time zone has its primary name in the IANA database (`Asia/Kolkata`, `Europe/Kyiv`). Node 24 gives the older names of
  CLDR (`Asia/Calcutta`, `Europe/Kiev`).
- `format` of a date writes the narrow space of CLDR (U+202F) as a plain one, as Node and the browsers do for the
  programs that split the text. `formatToParts` and the ranges keep it.

## R4. How a member written in TypeScript becomes a call

**Decision**: a module of `std/lang/` joins the program when a file of it writes the name of one of its members. It is
checked with the program, and after a check without errors `rtc-types` changes each call `xs.map(f)` into the call
`map(xs, f)` of the function that `std/lang/array.ts` declares, with the type arguments of the receiver and those the
checker inferred. The modules that no call reaches leave the program. The analysis, the lowering and the backends see
declared functions only, so a member is specialized, inlined and analysed for escape by the rules every function has.

A function whose first parameter is `self` is a member of the values, and any other a member of the global. A name that
ends in `$1` is the member called with one argument, and one that ends in `$f` the member called with a function as its
last argument; `with` is exported under its name, which no function can have. `std/lang/native.ts` declares without a body
what TypeScript cannot say: an element whose index is known to be good, the whole part of a number, a change of type
that the caller has proved, and the functions `rt_string_*` of 010 with their name in the form of TypeScript.

The names of the global scope (`parseFloat`, `String`) are the functions of `std/lang/globals.ts`. A constant such as
`Math.PI` is replaced by its number. A member that only calls a native function with its own parameters is replaced by a
call of the native one. A member that is read and not called (`xs.map(String)`, `const f = Math.max`) becomes the name of
its function; when that function is generic and is given to a parameter, its type arguments are those the parameter asks
for.

Some type parameters of a member's function take what the declaration of the member does not infer, and their name says
what: `Made` is the type of the elements of the result, `Held` the second type of the pairs of a list of pairs (of the
elements, when they are no pairs), and `Self` the type of the argument written with it. `Object.entries(o)` calls
`entries<Self, Held>`: the native function needs the shape of `o` and the type its list holds.

**Alternatives**: members lowered by hand in the compiler, which need their own rules in the analysis and in each
backend; members of a runtime library compiled beforehand, which cannot be specialized for the element type nor inline
the function they are given.

**Receivers of several kinds**: a call whose receiver is of an interface or a union that also admits an array, a string or
another primitive (`interface Listed { at(i: number): number | undefined }`) is not rewritten. The program asks what the
object is when it runs, and each kind runs its own function. The linking step keeps the functions of each kind next to the
call, so that the analysis counts them as called. An array seen as an interface is the same array for those functions,
which read and write it as one of `unknown`. A tuple is copied to an array for a member that only reads it, and has a
fixed size, so one that changes it throws (JD-054).
