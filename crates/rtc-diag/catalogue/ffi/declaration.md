+++
severity = "error"
summary = "A declaration of a C library in `native/` cannot be read."
help = "Write each function as `export function name(a: u32, b: Bytes): u32;` inside `declare module \"c:<name>\"`."
+++

rt reads the `.d.ts` files of `native/` to know the functions of the C libraries that the project calls. They have
modules `c:<name>` with functions and nothing else. The comment of a function says what TypeScript has no word for:
`@link` and the library of the linker, `@header` and the file that declares it in C, and `@blocking` for a function that
waits.

```ts
declare module "c:zlib" {
  export function crc32(crc: u64, bytes: Bytes, length: u32): u64; /* @link z @header zlib.h */
}
```
