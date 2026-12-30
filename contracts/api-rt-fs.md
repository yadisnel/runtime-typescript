# Contract: `rt:fs`

Exports of `rt:fs` and its `path` namespace.

Every function that takes a path throws a `TypeError` with `ERR_INVALID_PATH` when it is empty or has a NUL byte. An
operation gives `EAGAIN` when its core already has all the calls that it may have in the blocking pool (002 FR-017).

### `readFile`

```ts
function readFile(path: string | URL, options?: { signal?: AbortSignal }): Promise<Bytes>;
```

io_uring reads in 128 KiB blocks into one buffer; `FsError` with `code` `ENOENT`, `EACCES`, `EISDIR` and the rest of the POSIX names.

### `readText`

```ts
function readText(path: string | URL, encoding?: string): Promise<string>;
```

UTF-8 by default; other WHATWG encodings by label. A byte order mark at the start is not part of the text, and a byte
that is not UTF-8 becomes U+FFFD.

### `readJson`

```ts
function readJson<T>(path: string | URL): Promise<T>;
```

Through `json.parse<T>` (026).

### `writeFile`

```ts
function writeFile(path: string | URL, data: Bytes | Uint8Array | string | ReadableStream<Uint8Array>, options?: { mode?: i32; append?: boolean; atomic?: boolean; sync?: boolean }): Promise<void>;
```

`atomic` writes a temporary file in the same directory, `fsync`s it and renames it. The parts of a stream go to the file as
they come. With `atomic` they are kept in memory until the last one, and a stream that fails leaves the file as it was.

### `writeText`

```ts
function writeText(path: string | URL, text: string, options?: { atomic?: boolean }): Promise<void>;
```

`writeFile` with a text.

### `appendFile`

```ts
function appendFile(path: string | URL, data: Bytes | Uint8Array | string): Promise<void>;
```

`writeFile` with `append`.

### `exists`

```ts
function exists(path: string | URL): Promise<boolean>;
```

Whether the path names something, through links. An error other than that it is not there is an `FsError`.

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

Refuses `/`, the working folder of the process and the folders that contain it with `ERR_FS_UNSAFE_REMOVE`, with or without `recursive`. Of a
symbolic link only the link is removed. `force` accepts a path that is not there.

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

```ts
type WatchEvent = { kind: "create" | "modify" | "remove" | "rename" | "overflow"; path: string; from?: string };
```

The events of inotify. `from` is the old path in a `rename`. A move into what is watched is a `create` and a move out of it
is a `remove`. A file that another replaces with a rename, as an atomic write does, gives `modify`. A folder that appears
in a recursive watch is watched, and what it already has gives one `create` for each path. Equal events in a row may come
as one. The iteration ends after the `remove` of the watched folder. The watch starts with the first `next` of the
iteration and ends with it.

`overflow` has the watched path and means that the program has to read the folder again: changes came faster than they
were read, and some were lost or have no certain order.

### `open`

```ts
function open(path: string | URL, flags?: "r" | "r+" | "w" | "w+" | "a" | "a+" | "wx", options?: { mode?: i32; direct?: boolean }): Promise<FileHandle>;
```

`mode` has the permissions of a new file, before the mask of the process. `direct` opens the file with `O_DIRECT`: its
reads and writes do not go through the cache of the system. The lengths and the positions are then multiples of the block
of the disk, 4,096 bytes in most, and others are an `FsError` with `EINVAL`; the memory may be anywhere. A file system
without direct I/O gives the error of the system, `EINVAL` (D-087).

### `FileHandle`

```ts
private constructor();
```

A file that `open` gives. An operation after `close` is an `FsError` with `EBADF`.

### `FileHandle.prototype.read`

```ts
read(buf: Uint8Array, position?: i64): Promise<i64>;
```

Reads into `buf` from `position` on, and gives how many bytes it read: 0 at the end of the file, and fewer than `buf`
holds when the file has no more or the system gives fewer. Without a `position`, or with -1, it reads where the last such
read or write ended.

### `FileHandle.prototype.write`

```ts
write(data: Bytes | Uint8Array | string, position?: i64): Promise<i64>;
```

Writes all of `data` from `position` on, and gives how many bytes they are. Without a `position`, or with -1, it writes where
the last such read or write ended. A file opened with `a` or `a+` gets them at its end.

### `FileHandle.prototype.readAll`

```ts
readAll(): Promise<Bytes>;
```

The bytes from where the last read or write without a position ended to the end of the file.

### `FileHandle.prototype.stat`

```ts
stat(): Promise<FileInfo>;
```

As `stat`, of the open file.

### `FileHandle.prototype.truncate`

```ts
truncate(length: i64): Promise<void>;
```

Cuts the file to `length` bytes, or adds bytes of 0 up to them.

### `FileHandle.prototype.sync`

```ts
sync(): Promise<void>;
```

`fdatasync`.

### `FileHandle.prototype.readable`

```ts
readable(options?: { start?: i64; end?: i64 }): ReadableStream<Uint8Array>;
```

The bytes from `start` on, without the byte of `end`, or up to the end of the file. With only `end` they start at 0. Without
options it goes on from where the last read ended. The stream reads a part when somebody asks for it, and its end leaves the
file open.

### `FileHandle.prototype.writable`

```ts
writable(): WritableStream<Uint8Array>;
```

Writes where the last write ended. The end of the stream leaves the file open.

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

The parts that are not empty with a slash between them, normalized; `.` when there are none.

### `path.resolve`

```ts
function resolve(...parts: string[]): string;
```

The absolute path of the last absolute part and what follows it, normalized and without a slash at its end. Without an
absolute part it starts at the working directory of the process.

### `path.normalize`

```ts
function normalize(p: string): string;
```

The path without `.`, without repeated slashes and with each `..` taking the name before it. A slash at the end stays, and
an empty path is `.`.

### `path.dirname`

```ts
function dirname(p: string): string;
```

The path without its last name; `.` when it has one name, and `/` for the root.

### `path.basename`

```ts
function basename(p: string, ext?: string): string;
```

The last name of the path, without `ext` when it ends with it and is not only that.

### `path.extname`

```ts
function extname(p: string): string;
```

What the last name has from its last dot on; empty when it has no dot or only the first character is one.

### `path.relative`

```ts
function relative(from: string, to: string): string;
```

The path that goes from `from` to `to`, both resolved; empty when they are the same.

### `path.isAbsolute`

```ts
function isAbsolute(p: string): boolean;
```

Whether the path starts with a slash.

### `path.parse`

```ts
function parse(p: string): { root: string; dir: string; base: string; ext: string; name: string };
```

`dir` is all before the last name, `base` is that name, and `name` and `ext` are its two parts. `root` is `/` for an absolute
path, and empty for another.

### `path.format`

```ts
function format(p: { root?: string; dir?: string; base?: string; name?: string; ext?: string }): string;
```

The opposite of `parse`. `dir` goes before `root`, and `base` before `name` and `ext`. An `ext` without its dot gets one.

### `path.sep`

```ts
const sep: "/";
```

The slash.

### `path.fromFileUrl`

```ts
function fromFileUrl(u: string | URL): string;
```

The path of a `file:` URL, with its percent escapes decoded. Each of these is a `TypeError`:
`ERR_INVALID_URL` for a text that is no URL, `ERR_INVALID_URL_SCHEME` for another scheme, `ERR_INVALID_FILE_URL_HOST` for a
URL with a host, and `ERR_INVALID_FILE_URL_PATH` for one with an escaped slash.

### `path.toFileUrl`

```ts
function toFileUrl(p: string): URL;
```

The `file:` URL of the path, resolved. A slash at the end stays, and the characters that a URL gives a meaning are escaped.
