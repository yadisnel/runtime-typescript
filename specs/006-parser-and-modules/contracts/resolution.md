# Contract: module resolution

Rules apply in this order; the first that matches decides.

| # | Specifier | Target | Errors |
| --- | --- | --- | --- |
| 1 | `rt:<m>` or `rt:<m>/<sub>` | `<toolchain>/std/<m>/mod.ts` or the submodule it exports | `module::unknown-std` with the list of modules |
| 2 | `rtx:<m>` | `<toolchain>/std/rtx/<m>/mod.ts`; needs `[features] rtx = true` | `module::rtx-disabled` |
| 3 | `crate:<name>` | `.rt/types/crate/<name>.d.ts` generated from the crate (060) | `module::not-declared` |
| 4 | Relative `./` or `../` | FR-006 | `module::not-found`, `module::ambiguous`, `module::case-mismatch`, `module::outside-project` |
| 5 | Asset extension | Asset module (045) | `module::not-found` |
| 6 | Bare `<pkg>` or `<pkg>/<path>`, `@scope/pkg` | `rt.toml` dependency: path, git checkout or registry cache, then its `src/mod.ts` or the export map of its `rt.toml` | `module::not-declared`, `module::no-export` |
| 7 | `node:*`, `npm:*`, `http(s)://` | none | `module::unsupported-scheme` |
