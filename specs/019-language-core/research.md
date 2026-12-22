# Research: 019 Language core

## R1. test262 as the oracle

- Decision: test262 (BSD-3-Clause) at a pinned commit, filtered to the subset.
- Reason: it is the conformance suite of ECMAScript and ECMA-402; agreement on it is the measurable form of story 1.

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
