# Contract: module resolution

Rules apply in this order; the first that matches decides. A module belongs to one root: the project, the toolchain's
`std/`, a dependency of `rt.toml` (its folder, which the driver finds in the dependency cache, a path or a git
checkout) or a crate of `rt.toml`. The resolver reads files through the driver and resolves the same way on
every file system: names compare byte for byte, whatever the case rules of the disk.

| # | Specifier | Target | Errors |
| --- | --- | --- | --- |
| 1 | `rt:<m>` or `rt:<m>/<sub>` | `<toolchain>/std/<m>/mod.ts`, or `<toolchain>/std/<m>/<sub>.ts` | `module::unknown-std` with the list of modules, or of the submodules of `<m>` |
| 2 | `rtx:<m>` | `<toolchain>/std/rtx/<m>/mod.ts`; needs `[features] rtx = true` | `module::rtx-disabled`, `module::unknown-std` |
| 3 | `crate:<name>` or `c:<name>` | `.rt/types/crate/<name>.ts` or `.rt/types/c/<name>.ts` of the project, a module that rt writes from the crate or from the declaration of the C library | `module::not-declared` when `<name>` is no crate of `rt.toml` or no library of `native/`; `module::not-found` when the crate has not been built |
| 4 | Relative `./` or `../` with an asset extension | Asset module | `module::not-found`, `module::case-mismatch`, `module::outside-project` |
| 5 | Other relative `./` or `../` | The checks of the extension | `module::not-found`, `module::ambiguous`, `module::case-mismatch`, `module::outside-project`, `module::unsupported-extension` |
| 6 | Bare `<pkg>` or `<pkg>/<path>`, `@scope/pkg` or `@scope/pkg/<path>` | `rt.toml` dependency: the file its export map gives for `.` or `./<path>` (`package.exports`, by default `"." = "src/mod.ts"`) | `module::not-declared` (with `rt add <pkg>` as the rewrite, and the `rt:*` alternative of `contracts/npm-alternatives.md` for an npm package), `module::not-exported` with the list of exports; `module::not-found` when `rt.toml` names the package and nobody has downloaded it |
| 7 | Any other specifier with a scheme: `node:*`, `npm:*`, `http(s)://`, `jsr:*` | none | `module::unsupported-scheme` |

When the project is the standard library itself, `rt:<m>` is its own module and not a second copy of it.

A submodule of `rt:<m>` is a file of the folder `std/<m>/`. The module itself, its `native.ts` and what is in the folders
under it are its own: only the modules of `std/` import them, by a relative path. `std/lang/`, the language core,
is no module, and a program cannot import it. A `native.ts` of `std/` declares the native functions its module calls, as
the one of `std/lang/` does; in any other file a function without a body is an error.

A relative specifier resolves from the folder of the importing module and must stay inside that module's root:
`../` above the root, or a symbolic link whose target is outside it, is `module::outside-project`. A file name that
matches the specifier only when case is ignored is `module::case-mismatch` naming the file. Every error carries the
span of the specifier.
