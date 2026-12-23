# Specification 025: `rt:text`

**Branch**: `025-rt-text` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M2 · **Source**: the `rt:text` row of section 12.1.

## Summary

`rt:text` covers text work beyond the `String` methods: formatting in the style of Rust's `format!`, a string builder,
regular expressions written as a tagged template and compiled at build time with typed named groups, Unicode
segmentation, width and normalization, slugs and case conversions, wrapping and shortening by graphemes, HTML
escaping, string distance, and text templates checked against their variables at build time.

## User stories

### Story 1: format and build strings (P1)

As a developer, I want `format("{:>8.2}", x)` and a builder, so that formatted output needs no hand-written padding.

Independent test: the formatting table of the contract.

Acceptance scenarios:

1. Given `format("{name} has {} items", 3, { name: "Ana" })`, then the result is `Ana has 3 items`.

### Story 2: regular expressions checked at build time (P1)

As a developer, I want a wrong pattern to fail at build time and its groups typed.

Independent test: a pattern with a syntax error fails `rt check`; `m.groups.year` is typed `string`.

Acceptance scenarios:

1. Given ``const date = re`(?<year>\d{4})-(?<month>\d{2})` ``, when `date.captures("2026-12")` runs, then `year` is `"2026"`.

## Requirements

### Functional requirements

- **FR-001**: Every symbol of `contracts/api-rt-text.md` exists with its behaviour.
- **FR-002**: `format` and `formatTo` follow the specifier grammar of the contract; literal templates are checked at compile time with `text::format-args`.
- **FR-003**: `re` compiles at build time; a pattern without backreferences or lookaround compiles to a DFA when its tables fit in the limits of R1; `Regex.compile` makes the same tables at run time; both use ECMAScript syntax.
- **FR-004**: Unicode functions use the Unicode version of the toolchain's `rt-cldr` data and pass the Unicode conformance files (`GraphemeBreakTest.txt`, `WordBreakTest.txt`, `NormalizationTest.txt`).
- **FR-005**: `slugify`, the case functions, `shorten`, `wrap`, `dedent`, `indent`, `escapeHtml`, `unescapeHtml`, `levenshtein` and `similarity` follow the contract.
- **FR-006**: `Template` parses at compile time when its source is a literal or a `comptime` value and checks every variable against `Vars` (`text::template-var`).

### Success criteria

- **SC-001**: Every symbol has tests; the Unicode conformance files pass.
- **SC-002**: A DFA-compiled `re` matches at least 1 GB/s on ASCII input on x86_64 at 3 GHz.
- **SC-003**: `format` of five arguments under 200 ns.

## Edge cases

- A `re` pattern with a backreference: compiled with `regress`, still typed.
- A `re` pattern whose DFA is over the limits, such as ``re`(?:a|b)*a(?:a|b){20}` ``: compiled with `regress`, whose
  searches have the limit of steps of 056 FR-009.
- `shorten` with a width smaller than the ellipsis: returns the ellipsis cut to the width.
