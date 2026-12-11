# Research: 019 Language core

## R1. test262 as the oracle

- Decision: test262 (BSD-3-Clause) at a pinned commit, filtered to the subset.
- Reason: it is the conformance suite of ECMAScript and ECMA-402; agreement on it is the measurable form of story 1.

## R2. `regress` for regular expressions

- Decision: `regress`, imported as `rt-regex` (D-051).
- Reason: it implements ECMAScript regular expression syntax and semantics in Rust, including lookbehind, named
  groups, Unicode sets.

## R3. CLDR data generated per project

- Decision: `rt-cldrgen` generates the data of the locales of `[i18n] locales` only (D-034, D-050).
- Reason: full ICU data is tens of megabytes; most applications use a few locales.
