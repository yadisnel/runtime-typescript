# Contract: FFI

The attribute, imports, type mapping and declarations.

### `rt::export`

```ts
#[rt::export] / #[rt::export(blocking)] / #[rt::export(nocapture)]
```

A Rust attribute macro (crate `rt-export`) that generates the TypeScript declarations and the C-ABI shim of a function, struct or enum; `blocking` runs calls on the blocking pool and returns a promise (section 11.2); `nocapture` tells escape analysis the function keeps no reference to its arguments.

### `crate:<name>`

```ts
import { miniatura } from "crate:miniaturas";
```

Imports the generated declarations of a crate of `[crates]` or of a `crate = "…"` dependency.

### `type mapping`

```ts
i32, i64, u8, u32, u64, f32, f64, bool, &str, String, &[u8], Vec<u8>, Bytes, Option<T>, Result<T, E>, Vec<T>, #[rt::export] struct, #[rt::export] enum, async fn
```

Each Rust type maps to an rt type by `contracts/ffi-types.md`; slices borrow without copying for the duration of a non-blocking call; `Result::Err` becomes a thrown `Error` with the error's `Display` as message and its `code` when it implements `rt::ErrorCode`.

### `c library declarations`

```ts
declare module "c:zlib" { export function crc32(crc: u32, buf: Bytes, len: u32): u32 /* @link z @header zlib.h */; }
```

C libraries: function signatures declared in a `.d.ts` under `native/` with link and header annotations; called through the C ABI; `@blocking` annotation for blocking functions.

An annotation is in a comment of the function, before it or in its line. Several functions may share a `@link`, which is said once. The types are the numbers of `contracts/ffi-types.md`, `boolean` (`bool`), `string` (`const char *`; as a result, `string | undefined` when it may be `NULL`), `Bytes` (`const uint8_t *`), `Uint8Array` (`uint8_t *`, which the function may write) and `void`. The length of the bytes is another parameter, as in C.

rt writes a Rust crate that calls the functions, so that a C library has the same threads, errors and types as a crate. It is in `.rt/c/<name>/`, and the module that the program imports in `.rt/types/c/<name>.ts`.

### `[crates]`

```ts
[crates]
miniaturas = { path = "crates/miniaturas" }
```

Local crates of the project, built with the Rust toolchain found by `rt doctor` for the build target, with the runtime's ABI version.

The `Cargo.toml` of a crate asks for the crate `rt` of the version of the toolchain, `rt = "0.1"`. It is in `crates/` of the toolchain, with `rt-export` and `rt-export-syn` and the `Cargo.toml` of a workspace, which the repository has in `crates/rt-native/toolchain.toml`. rt gives it to cargo as a patch of the registry.
