# Contract: FFI

The attribute, imports, type mapping and declarations.

### `rt::export`

```ts
#[rt::export] / #[rt::export(blocking)] / #[rt::export(nocapture)]
```

A Rust attribute macro (crate `rt-export`) that generates the TypeScript declarations and the C-ABI shim of a function, struct or enum; `blocking` runs calls on the blocking pool and returns a promise (section 11.2); `nocapture` tells escape analysis (008) the function keeps no reference to its arguments.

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

### `[crates]`

```ts
[crates]
miniaturas = { path = "crates/miniaturas" }
```

Local crates of the project, built with the Rust toolchain found by `rt doctor` for the build target, with the runtime's ABI version.
