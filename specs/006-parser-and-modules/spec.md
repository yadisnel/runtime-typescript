# Specification 006: Parser and module graph

**Branch**: `006-parser-and-modules` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M0 · **Source**:
design document section 4.1 (parsing), sections 6.2 and 11; decisions D-017, D-046, D-051.

## Summary

The first phase of the compiler reads `.ts` and `.tsx` files with SWC, embedded in the compiler, and builds the module
graph of a program: the entry points (`src/main.ts`, every file under `src/routes/`, `src/middleware.ts`,
`src/config.ts`, tests), every module they import, and the kind of each import specifier (`rt:*`, `rtx:*`, `crate:*`, a
package of `rt.toml`, a relative path, an asset). No step runs Node. The graph keeps spans for every node so diagnostics
point at exact lines and columns, and gives each module a content hash that the cache of 018 uses. Cycles are allowed
and initialized in ECMAScript order.

## User stories

### Story 1: every file of a project parsed with exact positions (P1)

As a developer, I want syntax errors reported with the file, line and column and a clear message, so that I can fix
them without guessing.

Independent test: a corpus of 200 syntax errors, each with its expected diagnostic.

Acceptance scenarios:

1. Given a `.tsx` file with an unclosed tag, when `rt check` runs, then the diagnostic is `syntax::jsx-unclosed` with
   the span of the opening tag.
2. Given a file with a byte order mark and CRLF line endings, when parsed, then columns count UTF-16 units from the
   first character after the mark, as editors do.

### Story 2: imports resolve the same way every time (P1)

As a developer, I want each import to resolve to one module by fixed rules, so that builds are reproducible and errors
name the missing module.

Independent test: the resolution corpus covers each specifier kind with its expected target or diagnostic.

Acceptance scenarios:

1. Given `import { sql } from "rt:sql"`, when resolved, then the target is the `std/sql/mod.ts` module of the toolchain
   that built the program.
2. Given `import { x } from "./util"`, when both `util.ts` and `util/index.ts` exist, then the diagnostic is
   `module::ambiguous` naming both files.
3. Given `import fechas from "fechas"` and no `fechas` entry in `rt.toml`, then the diagnostic is `module::not-declared`
   with `rt add fechas` as the rewrite.
4. Given `import lodash from "lodash"` with `lodash` absent from `rt.toml`, then the diagnostic also says that npm
   packages are not supported and names the `rt:*` module that covers the most used functions of lodash.

### Story 3: the graph knows its entry points (P1)

As the compiler, I want the graph built from the project's entry points, so that unreachable modules are never compiled
and route files become routes (033).

Independent test: a project with five routes, a middleware and an unused file; the graph contains every reachable
module and not the unused one.

Acceptance scenarios:

1. Given `src/routes/perfil/[id].tsx`, when the graph is built, then it is an entry point with route pattern
   `/perfil/:id` and kind `page`.

## Requirements

### Functional requirements

- **FR-001**: Files with the extensions `.ts`, `.tsx`, `.mts` and `.d.ts` are parsed with `swc_ecma_parser` in
  TypeScript mode, with JSX on for `.tsx`, decorators of the standard proposal on, and the ECMAScript version of 003.
- **FR-002**: `.js`, `.jsx`, `.cjs`, `.mjs` and `.json` imports are rejected with `module::unsupported-extension`, except
  `.json` files imported with `with { type: "json" }`, which become typed constants (their type inferred from the
  content).
- **FR-003**: Every syntax error becomes a diagnostic with a code of the `syntax::` family, the span and the message of
  `contracts/syntax-codes.md`; parsing continues after an error to report up to 100 errors per file. Each file is
  parsed on a thread with a 256 MiB stack, and code nested deeper than 1,000 levels is `syntax::too-deep` at the
  innermost opening instead of overflowing that stack. A file that is not UTF-8 is `syntax::invalid-utf8` at its first
  bad byte, and one larger than SWC's 32-bit positions hold (4,294,967,293 bytes) is `syntax::too-large`.
- **FR-004**: Spans store the byte offset from the first byte after a leading byte order mark; diagnostics show line
  and column in UTF-16 code units from 1; LF, CRLF and CR each count as one line break, as in LSP positions.
- **FR-005**: Specifiers resolve by the rules of `contracts/resolution.md`, in its order, with no file system access
  outside the project, the toolchain's `std/`, the dependency cache and the `crates/` of the project.
- **FR-006**: A relative specifier without extension tries `<p>.ts`, `<p>.tsx`, `<p>/index.ts`, `<p>/index.tsx`; two
  matches are `module::ambiguous`; none is `module::not-found` with the paths tried.
- **FR-007**: A bare specifier must be a dependency of `rt.toml`; otherwise `module::not-declared` with `rt add <name>`
  as the rewrite. When the name is one of the 500 most downloaded npm packages (a list in
  `crates/rtc-resolve/data/npm-top.txt`) or a package of `contracts/npm-alternatives.md`, the diagnostic says that rt
  does not use npm packages, and for a package of that table it names the `rt:*` alternative.
- **FR-008**: `crate:<name>` resolves to the generated declarations of a crate of `rt.toml` (060); `rt:<module>` and
  `rtx:<module>` to the standard library of the toolchain, and `rt:<module>/<sub>` to a submodule the module exports.
  In the project of the standard library itself, `rt:*` names its own modules.
- **FR-009**: Asset imports (`.png`, `.jpg`, `.jpeg`, `.webp`, `.avif`, `.gif`, `.svg`, `.css`, `.module.css`,
  `.woff2`, `.ttf`, `.otf`, `.txt`, `.md`) become asset modules of 045; a missing asset file is `module::not-found`.
- **FR-010**: The entry points are `src/main.ts` if present, every `.ts` and `.tsx` file under `src/routes/`,
  `src/middleware.ts` and every `middleware.ts` under `src/routes/`, `src/config.ts`, every `*.server.ts` under `src/`
  (the server functions of 044), the files of `package.exports` (059), or `src/mod.ts` when it is there and the manifest
  has no `package.exports`, and for tests every `.ts` and `.tsx` file under `tests/` and every `*.test.ts` and
  `*.test.tsx` under `src/`. Declaration files are not entry points.
- **FR-011**: Route files map to patterns by `contracts/routes.md`; the graph records each entry point's kind (`main`,
  `page`, `endpoint`, `middleware`, `layout`, `config`, `test`, `server-functions`, `export`); a middleware or a layout records the
  pattern of the folder it covers.
- **FR-012**: Only modules reachable from the entry points are part of the graph; `*.server.ts` modules are marked
  server-only, and an import of one from island code is `module::server-in-client` (044). Island code is every module
  that the island modules of 043 reach through value imports; 044 names the imports it accepts (queries, actions and
  streams).
- **FR-013**: Import cycles are allowed; modules initialize in ECMAScript post-order; a read of a binding before its
  module ran throws `ReferenceError` `ERR_TDZ`, and the compiler reports `module::tdz-certain` when the read is certain at
  compile time: a `let`, `const`, `class` or default-expression binding of a module of the same cycle that runs later,
  read at the top level outside functions and outside branches that may not run (the right of `&&`, `||` and `??`, the
  arms of `?:`, statements under `if` or a loop).
- **FR-014**: Each module has a content hash: BLAKE3 of its bytes, the hashes of its direct imports' interface
  (exported types and signatures) and the compiler options that affect it (018). The interface is the module printed
  back without comments, with the bodies of functions and methods whose return type is written emptied, the
  initializers of variables whose type is written left out, constructor bodies emptied and loose top-level statements
  dropped; what a type is inferred from stays. A module without a syntax tree (an asset, a file that does not parse)
  has its bytes as its interface.
- **FR-015**: Parsing and resolution run in parallel on all host cores: the graph loads each frontier of new modules
  through a pool the driver gives, and is the same whatever the pool; the graph of a 200-module project builds in under
  150 ms. A check lists each folder and follows each path once, whatever the imports that go through it, and the next
  check reads them again.

### Success criteria

- **SC-001**: The syntax corpus (200 errors) and the resolution corpus (every row of `contracts/resolution.md`) pass.
- **SC-002**: Parsing reaches 50 MB/s of TypeScript per host core.
- **SC-003**: Building the graph of `examples/modules-200` takes under 150 ms on 8 host cores.

## Edge cases

- A file that is not valid UTF-8: `syntax::invalid-utf8` at the first invalid byte.
- Expressions, statements or types nested 1,001 levels deep: `syntax::too-deep`, and the compiler goes on with the
  other files.
- Two routes that map to the same pattern (`a/index.ts` and `a.ts`): `route::duplicate` naming both.
- A symlink inside `src/` pointing outside the project: `module::outside-project`.
- Case-only differences between a specifier and a file name: `module::case-mismatch`, because the result would differ
  across file systems.
