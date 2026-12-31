// The exports of `rt:fs` as its contracts declare them, for the programs of the suites until `std/fs` exists.

import type { Bytes } from "rt:bytes";
import type { Timestamp } from "rt:time";

export declare function readFile(path: string | URL, options?: { signal?: AbortSignal }): Promise<Bytes>;

export declare function readText(path: string | URL, encoding?: string): Promise<string>;

export declare function readJson<T>(path: string | URL): Promise<T>;

export declare function writeFile(path: string | URL, data: Bytes | Uint8Array | string | ReadableStream<Uint8Array>, options?: { mode?: i32; append?: boolean; atomic?: boolean; sync?: boolean }): Promise<void>;

export declare function writeText(path: string | URL, text: string, options?: { atomic?: boolean }): Promise<void>;

export declare function appendFile(path: string | URL, data: Bytes | Uint8Array | string): Promise<void>;

export declare function exists(path: string | URL): Promise<boolean>;

export declare function stat(path: string | URL): Promise<FileInfo>;

export declare function lstat(path: string | URL): Promise<FileInfo>;

export declare function readDir(path: string | URL, options?: { recursive?: boolean }): AsyncIterable<DirEntry>;

export declare function mkdir(path: string | URL, options?: { recursive?: boolean; mode?: i32 }): Promise<void>;

export declare function remove(path: string | URL, options?: { recursive?: boolean; force?: boolean }): Promise<void>;

export declare function rename(from: string | URL, to: string | URL): Promise<void>;

export declare function copy(from: string | URL, to: string | URL, options?: { recursive?: boolean; overwrite?: boolean }): Promise<void>;

export declare function symlink(target: string, path: string | URL): Promise<void>;

export declare function readLink(path: string | URL): Promise<string>;

export declare function realPath(path: string | URL): Promise<string>;

export declare function chmod(path: string | URL, mode: i32): Promise<void>;

export declare function chown(path: string | URL, uid: i32, gid: i32): Promise<void>;

export declare function utimes(path: string | URL, atime: Timestamp, mtime: Timestamp): Promise<void>;

export declare function tempDir(prefix?: string): Promise<TempDir>;

export declare function tempFile(prefix?: string, suffix?: string): Promise<TempFile>;

export declare function watch(path: string | URL, options?: { recursive?: boolean; signal?: AbortSignal }): AsyncIterable<WatchEvent>;

export declare function open(path: string | URL, flags?: "r" | "r+" | "w" | "w+" | "a" | "a+" | "wx", options?: { mode?: i32; direct?: boolean }): Promise<FileHandle>;

export interface FileInfo { size: i64; kind: "file" | "dir" | "symlink" | "other"; mode: i32; mtime: Timestamp; atime: Timestamp; ctime: Timestamp; birthtime: Timestamp | null; uid: i32; gid: i32; ino: u64; dev: u64; nlink: i64 }

export interface DirEntry { name: string; path: string; kind: "file" | "dir" | "symlink" | "other" }

export declare class FsError extends Error { code: string; path: string; syscall: string; errno: i32 }

export declare class FileHandle {
  private constructor();
  read(buf: Uint8Array, position?: i64): Promise<i64>;
  write(data: Bytes | Uint8Array | string, position?: i64): Promise<i64>;
  readAll(): Promise<Bytes>;
  stat(): Promise<FileInfo>;
  truncate(length: i64): Promise<void>;
  sync(): Promise<void>;
  readable(options?: { start?: i64; end?: i64 }): ReadableStream<Uint8Array>;
  writable(): WritableStream<Uint8Array>;
  close(): Promise<void>;
}

export declare const path: {
  join(...parts: string[]): string;
  resolve(...parts: string[]): string;
  normalize(p: string): string;
  dirname(p: string): string;
  basename(p: string, ext?: string): string;
  extname(p: string): string;
  relative(from: string, to: string): string;
  isAbsolute(p: string): boolean;
  parse(p: string): { root: string; dir: string; base: string; ext: string; name: string };
  format(p: { root?: string; dir?: string; base?: string; name?: string; ext?: string }): string;
  readonly sep: "/";
  fromFileUrl(u: string | URL): string;
  toFileUrl(p: string): URL;
};

// What the contracts name and do not declare.

export interface TempDir extends AsyncDisposable { readonly path: string }
export interface TempFile extends AsyncDisposable { readonly path: string }
export interface WatchEvent { kind: "create" | "modify" | "remove" | "rename" | "overflow"; path: string; from?: string }
