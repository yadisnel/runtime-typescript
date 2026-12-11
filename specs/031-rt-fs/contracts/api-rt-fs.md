# Contract: `rt:fs`

Exports of `rt:fs` and its `path` namespace.

### `readFile`

```ts
function readFile(path: string | URL, options?: { signal?: AbortSignal }): Promise<Bytes>;
```

io_uring reads in 128 KiB blocks into one buffer; `FsError` with `code` `ENOENT`, `EACCES`, `EISDIR` and the rest of the POSIX names.

### `readText`

```ts
function readText(path: string | URL, encoding?: string): Promise<string>;
```

UTF-8 by default; other WHATWG encodings by label.

### `readJson`

```ts
function readJson<T>(path: string | URL): Promise<T>;
```

Through `json.parse<T>` (026).

### `writeFile`

```ts
function writeFile(path: string | URL, data: Bytes | Uint8Array | string | ReadableStream<Uint8Array>, options?: { mode?: i32; append?: boolean; atomic?: boolean; sync?: boolean }): Promise<void>;
```

`atomic` writes a temporary file in the same directory, `fsync`s it and renames it.

### `writeText`

```ts
function writeText(path: string | URL, text: string, options?: { atomic?: boolean }): Promise<void>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `appendFile`

```ts
function appendFile(path: string | URL, data: Bytes | Uint8Array | string): Promise<void>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `exists`

```ts
function exists(path: string | URL): Promise<boolean>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `stat`

```ts
function stat(path: string | URL): Promise<FileInfo>;
```

`statx`.

### `lstat`

```ts
function lstat(path: string | URL): Promise<FileInfo>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `readDir`

```ts
function readDir(path: string | URL, options?: { recursive?: boolean }): AsyncIterable<DirEntry>;
```

`getdents64` in the blocking pool or io_uring when available.

### `mkdir`

```ts
function mkdir(path: string | URL, options?: { recursive?: boolean; mode?: i32 }): Promise<void>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `remove`

```ts
function remove(path: string | URL, options?: { recursive?: boolean; force?: boolean }): Promise<void>;
```

Refuses `/` and the project root with `ERR_FS_UNSAFE_REMOVE`.

### `rename`

```ts
function rename(from: string | URL, to: string | URL): Promise<void>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `copy`

```ts
function copy(from: string | URL, to: string | URL, options?: { recursive?: boolean; overwrite?: boolean }): Promise<void>;
```

`copy_file_range` when possible.

### `symlink`

```ts
function symlink(target: string, path: string | URL): Promise<void>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `readLink`

```ts
function readLink(path: string | URL): Promise<string>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `realPath`

```ts
function realPath(path: string | URL): Promise<string>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `chmod`

```ts
function chmod(path: string | URL, mode: i32): Promise<void>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `chown`

```ts
function chown(path: string | URL, uid: i32, gid: i32): Promise<void>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `utimes`

```ts
function utimes(path: string | URL, atime: Timestamp, mtime: Timestamp): Promise<void>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `tempDir`

```ts
function tempDir(prefix?: string): Promise<TempDir>;
```

Removed when disposed (`await using`).

### `tempFile`

```ts
function tempFile(prefix?: string, suffix?: string): Promise<TempFile>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `watch`

```ts
function watch(path: string | URL, options?: { recursive?: boolean; signal?: AbortSignal }): AsyncIterable<WatchEvent>;
```

inotify; events `create`, `modify`, `remove`, `rename` with paths.

### `open`

```ts
function open(path: string | URL, flags?: "r" | "r+" | "w" | "w+" | "a" | "a+" | "wx", mode?: i32): Promise<FileHandle>;
```

Direct I/O (`O_DIRECT`) when `direct: true` is passed through the flags object form.

### `FileHandle`

```ts
private constructor();
```

Behaviour as described; errors carry the stable codes of this specification.

### `FileHandle.prototype.read`

```ts
read(buf: Uint8Array, position?: i64): Promise<i64>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `FileHandle.prototype.write`

```ts
write(data: Bytes | Uint8Array | string, position?: i64): Promise<i64>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `FileHandle.prototype.readAll`

```ts
readAll(): Promise<Bytes>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `FileHandle.prototype.stat`

```ts
stat(): Promise<FileInfo>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `FileHandle.prototype.truncate`

```ts
truncate(length: i64): Promise<void>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `FileHandle.prototype.sync`

```ts
sync(): Promise<void>;
```

`fdatasync`.

### `FileHandle.prototype.readable`

```ts
readable(options?: { start?: i64; end?: i64 }): ReadableStream<Uint8Array>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `FileHandle.prototype.writable`

```ts
writable(): WritableStream<Uint8Array>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `FileHandle.prototype.close`

```ts
close(): Promise<void>;
```

Also by `await using`.

### `FileInfo`

```ts
interface FileInfo { size: i64; kind: "file" | "dir" | "symlink" | "other"; mode: i32; mtime: Timestamp; atime: Timestamp; ctime: Timestamp; birthtime: Timestamp | null; uid: i32; gid: i32; ino: u64; dev: u64; nlink: i64 }
```

Behaviour as described; errors carry the stable codes of this specification.

### `DirEntry`

```ts
interface DirEntry { name: string; path: string; kind: "file" | "dir" | "symlink" | "other" }
```

Behaviour as described; errors carry the stable codes of this specification.

### `FsError`

```ts
class FsError extends Error { code: string; path: string; syscall: string; errno: i32 }
```

`code` is the POSIX name (`ENOENT`…).

### `path.join`

```ts
function join(...parts: string[]): string;
```

Behaviour as described; errors carry the stable codes of this specification.

### `path.resolve`

```ts
function resolve(...parts: string[]): string;
```

Relative to the process working directory.

### `path.normalize`

```ts
function normalize(p: string): string;
```

Behaviour as described; errors carry the stable codes of this specification.

### `path.dirname`

```ts
function dirname(p: string): string;
```

Behaviour as described; errors carry the stable codes of this specification.

### `path.basename`

```ts
function basename(p: string, ext?: string): string;
```

Behaviour as described; errors carry the stable codes of this specification.

### `path.extname`

```ts
function extname(p: string): string;
```

Behaviour as described; errors carry the stable codes of this specification.

### `path.relative`

```ts
function relative(from: string, to: string): string;
```

Behaviour as described; errors carry the stable codes of this specification.

### `path.isAbsolute`

```ts
function isAbsolute(p: string): boolean;
```

Behaviour as described; errors carry the stable codes of this specification.

### `path.parse`

```ts
function parse(p: string): { root: string; dir: string; base: string; name: string; ext: string };
```

Behaviour as described; errors carry the stable codes of this specification.

### `path.format`

```ts
function format(p: { dir?: string; base?: string; name?: string; ext?: string }): string;
```

Behaviour as described; errors carry the stable codes of this specification.

### `path.sep`

```ts
const sep: "/";
```

Behaviour as described; errors carry the stable codes of this specification.

### `path.fromFileUrl`

```ts
function fromFileUrl(u: string | URL): string;
```

Behaviour as described; errors carry the stable codes of this specification.

### `path.toFileUrl`

```ts
function toFileUrl(p: string): URL;
```

Behaviour as described; errors carry the stable codes of this specification.
