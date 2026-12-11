# Contract: FFI type mapping

| Rust | rt | Passing |
| --- | --- | --- |
| `i32`, `i64`, `u8`, `u32`, `u64`, `f32`, `f64`, `bool` | the same numeric types, `boolean` | by value |
| `&str` | `string` | borrowed UTF-8 view; lone surrogates replaced (D-018) |
| `String` | `string` | copied into the caller's region |
| `&[u8]`, `&mut [u8]` | `Bytes`, `Uint8Array` | borrowed for non-blocking calls; copied for blocking calls |
| `Vec<u8>`, `bytes::Bytes`-like `rt::Bytes` | `Bytes` | moved |
| `Option<T>` | `T \| undefined` | |
| `Result<T, E>` | `T`, throws on `Err` | |
| `Vec<T>` of mapped `T` | `T[]` | copied |
| `#[rt::export] struct` | object type with the same fields | copied by fields |
| `#[rt::export] enum` (unit variants) | union of string literals | |
| `#[rt::export] enum` (data variants) | discriminated union with `kind` | |
| `async fn` | `Promise<T>` | polled on the core by an adapter |
