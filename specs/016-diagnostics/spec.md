# Specification 016: Diagnostics

**Branch**: `016-diagnostics` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M0 · **Source**: agent-development review of 11-12-2026 (D-055); design
document sections 2.1 (clear errors), 4.3; decisions D-038.

## Summary

Every message of the compiler has the same form: a stable code, a severity, the exact span, the reason in plain words
and, for strict-mode rejections, a suggested rewrite shown as code. The format of section 4.3 is the terminal form; the
same diagnostic also goes out as JSON for tools and as LSP diagnostics with code actions (064). This specification owns
the diagnostics engine and the catalogue: the list of every code of every family (`syntax`, `module`, `route`, `type`,
`strict`, `num`, `comptime`, `build`, `project`, `dep`, `lint`, `ffi`, `ui`, `fn`, `asset`), each with its message
template, its help text and its test.

## User stories

### Story 1: a diagnostic I can act on (P1)

As a developer, I want each error to tell me where, why and what to write instead, so that I fix it without searching.

Independent test: every code of the catalogue has a program in the suites of 003, 006, 007 or here, with its expected
terminal output.

Acceptance scenarios:

1. Given the program of section 4.3, when `rt check` runs, then the output is the block of `contracts/terminal-format.md`
   for `strict::dynamic-key`, with the source line, the caret span, the reason and the `help` with the rewrite.
2. Given `rt check --format json`, when the same program is checked, then one JSON object per diagnostic with the
   fields of `contracts/json-format.md` is printed.

### Story 2: an explanation for every code (P2)

As a developer, I want `rt explain strict::dynamic-key` to print a longer explanation with examples, so that I learn
the rule once.

Acceptance scenarios:

1. Given any code of the catalogue, when `rt explain <code>` runs, then it prints the explanation page of that code,
   with a wrong and a right example that both compile as stated (checked by a test).

## Requirements

### Functional requirements

- **FR-001**: A diagnostic has: code (`family::name`), severity (`error`, `warning`, `note`), primary span, optional
  secondary spans with labels, message, optional `help` text, optional rewrite (a list of text edits), and notes.
- **FR-002**: The terminal format is `contracts/terminal-format.md`: colours when the output is a terminal and `NO_COLOR`
  is unset, source lines with line numbers, carets under the span (UTF-16 aware for alignment of wide characters by
  their display width), and the rewrite rendered as code lines prefixed by `|`.
- **FR-003**: `--format json` prints one object per line (`contracts/json-format.md`); `--format sarif` prints a SARIF
  2.1.0 log for code-scanning tools.
- **FR-004**: The catalogue `crates/rtc-diag/catalogue/` has one page per code, `<family>/<name>.md`: its severity, a
  one-sentence summary, the general help, the explanation, and a wrong and a right example. The build of `rtc-diag`
  generates the code enum from the pages and fails when a page lacks something, and a test fails when a compiler crate
  names a code without a page. The message of a diagnostic is written by the check that finds it, which knows the types and
  the names involved; the rewrites that need only the syntax are added after the checks.
- **FR-005**: Every code listed by 003, 004, 006, 007, 015 and the later specifications is in the catalogue; this
  specification's `contracts/catalogue-index.md` lists the families and the specification that owns each.
- **FR-006**: `rt explain <code>` prints the explanation; `rt explain --list` prints every code with its one-line
  summary.
- **FR-007**: Diagnostics are ordered by file and position, deduplicated (same code and span), and limited to 100 per
  file with a final note giving the count of the rest.
- **FR-008**: Warnings never stop a build unless `--deny-warnings` or `[build] deny_warnings = true`.
- **FR-009**: Every diagnostic with a rewrite exposes it as an LSP code action (064) and through `rt fix`, which applies
  the machine-applicable rewrites to the files. `contracts/rewrites.md` lists them, with the conditions of each one, and
  says how `rt fix` works: it makes no rewrite that gives an error the program did not have.
- **FR-010**: Messages are English, in the second person when addressing the developer, following the prose rules of
  `CLAUDE.md`; `scripts/check-prose.sh` checks the catalogue's explanation pages.
- **FR-011**: The catalogue includes habit diagnostics: patterns of other frameworks recognized in rt code with a targeted rewrite. At least React hooks and components (`useState`, `useEffect`, `useContext`, `className` handlers in server components), Next.js APIs (`next/link`, `next/navigation`, `getServerSideProps`, `"use client"`, `"use server"`, `"use cache"`), Express and Node handlers (`(req, res) => …`, `res.json`, `process.env`, `fs`, `Buffer`), Prisma, Drizzle and Knex calls, zod schemas, and `fetch` patterns with `any`; each with its code in the `habit::` family.
- **FR-012**: `crates/rtc-diag/catalogue/equivalents.toml` is the equivalence table from APIs of other frameworks to rt, each row with the rt construct, a short example and notes; `rt explain --from <api>` and the `rt_equivalent` MCP tool (064) read it, and a test checks that every rt example in it compiles.

### Success criteria

- **SC-001**: Every catalogue code has at least one program that produces it, with its expected output, in a suite.
- **SC-002**: Every rewrite applied by `rt fix` to its test program produces a program without that diagnostic.
- **SC-003**: The catalogue passes the prose check.
- **SC-004**: Each habit diagnostic has a program written in the style of the other framework that produces it, and its rewrite compiles; the equivalence table has at least 300 rows and every example compiles.

## Edge cases

- A span that covers several lines: carets on the first line and a vertical bar on the following ones, as in rustc.
- Tabs in source lines: rendered as 4 spaces with carets adjusted.
- A diagnostic in a file of the standard library or a dependency: shown with its path and marked `(in rt:… )` or
  `(in dependency …)`.
