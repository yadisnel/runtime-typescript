# Contract: `rt:comptime`

What a closure of `comptime` can read during the build. A path is relative to the folder of the `rt.toml` of the
code that has the call, with `/` between its names.

A path that no pattern of `[comptime] read` declares ends the build with `comptime::denied-read`. A declared path that is not
there throws an `Error` with the code `ENOENT`, which the closure can catch. Outside `comptime` the three functions throw an
`Error` with the code `ERR_NOT_COMPTIME`.

A page that the build makes can also use `readFile`, `readText`, `readJson` and `exists` of `rt:fs` with a declared
path. The build makes the page again when what they read changes.

Two builds of the same code give the same executable. Random bytes, the folder of the process and what the system says
of a path (`stat`, `lstat`, `readDir`, `readLink` and `realPath` of `rt:fs`) end the build with
`comptime::not-reproducible`.
What a closure prints goes to the standard error of the build, up to 16 MiB for each worker.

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
