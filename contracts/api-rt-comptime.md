# Contract: `rt:comptime`

What a closure of `comptime` can read during the build (FR-005). A path is relative to the folder of the `rt.toml` of the
code that has the call, with `/` between its names.

A path that no pattern of `[comptime] read` declares ends the build with `comptime::denied-read`. A declared path that is not
there throws an `Error` with the code `ENOENT`, which the closure can catch. Outside `comptime` the three functions throw an
`Error` with the code `ERR_NOT_COMPTIME`.

### `readText`

```ts
export function readText(path: string): string;
```

The text of a file. Bytes that are not UTF-8 throw a `TypeError` with the code `ERR_ENCODING_INVALID_DATA`.

### `readBytes`

```ts
export function readBytes(path: string): Uint8Array;
```

The bytes of a file.

### `readDir`

```ts
export function readDir(path: string): string[];
```

The names in a folder that `[comptime] read` declares or that lead to one, in the order of their bytes.
