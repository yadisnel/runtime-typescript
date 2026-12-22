# Contract: module resolution

Rules apply in this order; the first that matches decides. A module belongs to one root: the project, the toolchain's
`std/`, a dependency of `rt.toml` (its folder, which the driver finds in the dependency cache, a path or a git
checkout, 059) or a crate of `rt.toml` (060). The resolver reads files through the driver and resolves the same way on
every file system: names compare byte for byte, whatever the case rules of the disk.

| # | Specifier | Target | Errors |
| --- | --- | --- | --- |
| 1 | `rt:<m>` or `rt:<m>/<sub>` | `<toolchain>/std/<m>/mod.ts`, or `<toolchain>/std/<m>/<sub>.ts` | `module::unknown-std` with the list of modules, or of the submodules of `<m>` |
| 2 | `rtx:<m>` | `<toolchain>/std/rtx/<m>/mod.ts`; needs `[features] rtx = true` | `module::rtx-disabled`, `module::unknown-std` |
| 3 | `crate:<name>` | `.rt/types/crate/<name>.d.ts` of the project, generated from the crate (060) | `module::not-declared` when `<name>` is not in `[crates]` |
| 4 | Relative `./` or `../` with an asset extension (FR-009) | Asset module (045) | `module::not-found`, `module::case-mismatch`, `module::outside-project` |
| 5 | Other relative `./` or `../` | FR-006, the extension checks of FR-002 | `module::not-found`, `module::ambiguous`, `module::case-mismatch`, `module::outside-project`, `module::unsupported-extension` |
| 6 | Bare `<pkg>` or `<pkg>/<path>`, `@scope/pkg` or `@scope/pkg/<path>` | `rt.toml` dependency: the file its export map gives for `.` or `./<path>` (`package.exports`, by default `"." = "src/mod.ts"`) | `module::not-declared` (with `rt add <pkg>` as the rewrite, and the `rt:*` alternative of `contracts/npm-alternatives.md` for an npm package), `module::no-export` with the list of exports |
| 7 | Any other specifier with a scheme: `node:*`, `npm:*`, `http(s)://`, `jsr:*` | none | `module::unsupported-scheme` |

A submodule of `rt:<m>` is a file of the folder `std/<m>/`. The module itself, its `native.ts` and what is in the folders
under it are its own: only the modules of `std/` import them, by a relative path. `std/lang/`, the language core of 019,
is no module, and a program cannot import it. A `native.ts` of `std/` declares the native functions its module calls, as
the one of `std/lang/` does (019 FR-017); in any other file a function without a body is an error of 003.

A relative specifier resolves from the folder of the importing module and must stay inside that module's root:
`../` above the root, or a symbolic link whose target is outside it, is `module::outside-project`. A file name that
matches the specifier only when case is ignored is `module::case-mismatch` naming the file. Every error carries the
span of the specifier.
