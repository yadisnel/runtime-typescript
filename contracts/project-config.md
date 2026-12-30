# Contract: `tsconfig.json` of an rt project

`rt new` writes this file. `rt check` reads it and warns with `project::tsconfig-drift` when an option of the
"required" column has another value or is absent, also when the file takes it from another with `extends`. A project
without the file has no warning.

| Option | Required value | Reason |
| --- | --- | --- |
| `compilerOptions.strict` | `true` | The checker assumes every strict flag |
| `compilerOptions.noUncheckedIndexedAccess` | `true` | `arr[i]` is `T \| undefined` (FR-018) |
| `compilerOptions.exactOptionalPropertyTypes` | `true` | Optional fields have a presence bit |
| `compilerOptions.noImplicitOverride` | `true` | Vtables follow `override` |
| `compilerOptions.useUnknownInCatchVariables` | `true` | Narrowed to `Error` by rt (FR-014) |
| `compilerOptions.noFallthroughCasesInSwitch` | `true` | |
| `compilerOptions.target` | `"ES2024"` | Semantics of the reference engine |
| `compilerOptions.lib` | `["ES2025", "ESNext.Array", "ESNext.Disposable", "ESNext.TypedArrays", "DOM", "DOM.Iterable"]` | The members of 019, which has the library of ES2025, `Array.fromAsync` and the base64 and hex methods of `Uint8Array`; the DOM part declares `console` and the timers, and `ESNext.Disposable` what `using` needs |
| `compilerOptions.module` | `"preserve"` | rt resolves modules itself |
| `compilerOptions.moduleResolution` | `"bundler"` | `rt:*` mapped by `paths` |
| `compilerOptions.moduleDetection` | `"force"` | Every file is a module, as rt compiles it (006), so top-level `await` in `src/main.ts` type-checks (FR-017) |
| `compilerOptions.paths` | `{ "rt:*": ["./.rt/types/rt/*"], "rtx:*": ["./.rt/types/rtx/*"], "crate:*": ["./.rt/types/crate/*"], "c:*": ["./.rt/types/c/*"] }` | Types written by `rt check`; TypeScript 7 takes only relative targets (TS5090) |
| `compilerOptions.jsx` | `"react-jsx"` | FR-026 |
| `compilerOptions.jsxImportSource` | `"rt:ui"` | FR-026 |
| `compilerOptions.experimentalDecorators` | absent or `false` | FR-020 |
| `compilerOptions.types` | `[]` | No ambient Node types |
| `include` | `["rt-env.d.ts", "src", "tests"]` | |
