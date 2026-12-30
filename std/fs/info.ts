// What the system says of a file (031 FR-001).

import type { Call } from "../lang/calls.ts";
import { nanosOf, Timestamp, timestampOf } from "../time/timestamp.ts";
import { answered, done, LSTAT, pathCall, SET_TIMES, STAT } from "./calls.ts";
import { pathOf } from "./file.ts";
import { numberOf, wrapped } from "./native.ts";

export type FileKind = "file" | "dir" | "symlink" | "other";

/** In the order of the integers of `crates/rt-std-fs/src/calls.rs`. */
export const FILE_KINDS: readonly FileKind[] = ["file", "dir", "symlink", "other"];

/** The places in the answer, those of `numbers_of` in `crates/rt-std-fs/src/calls.rs`; a time takes two. */
const SIZE: i64 = 0;
const KIND: i64 = 1;
const MODE: i64 = 2;
const MODIFIED: i64 = 3;
const ACCESSED: i64 = 5;
const CHANGED: i64 = 7;
const CREATED: i64 = 9;
const HAS_CREATED: i64 = 11;
const USER: i64 = 12;
const GROUP: i64 = 13;
const INODE: i64 = 14;
const DEVICE: i64 = 15;
const LINKS: i64 = 16;

/** What the system knows of a file: its size, its kind, its permissions and its dates. */
export interface FileInfo {
  size: i64;
  kind: FileKind;
  mode: i32;
  mtime: Timestamp;
  atime: Timestamp;
  ctime: Timestamp;
  birthtime: Timestamp | null;
  uid: i32;
  gid: i32;
  ino: u64;
  dev: u64;
  nlink: i64;
}

function timeAt(call: Call, place: i64): Timestamp {
  return timestampOf(call.numberAt(place), call.numberAt(place + 1));
}

/** Runs a call that gives what the system says of a file. */
export async function infoFrom(call: Call): Promise<FileInfo> {
  await answered(call);
  const info: FileInfo = {
    size: call.numberAt(SIZE),
    kind: FILE_KINDS[numberOf(call.numberAt(KIND))] ?? "other",
    mode: wrapped<i64, i32>(call.numberAt(MODE)),
    mtime: timeAt(call, MODIFIED),
    atime: timeAt(call, ACCESSED),
    ctime: timeAt(call, CHANGED),
    birthtime: call.numberAt(HAS_CREATED) === 0 ? null : timeAt(call, CREATED),
    uid: wrapped<i64, i32>(call.numberAt(USER)),
    gid: wrapped<i64, i32>(call.numberAt(GROUP)),
    ino: wrapped<i64, u64>(call.numberAt(INODE)),
    dev: wrapped<i64, u64>(call.numberAt(DEVICE)),
    nlink: call.numberAt(LINKS),
  };
  call.end();
  return info;
}

/**
 * The size, the dates and the type of a file; of a symbolic link, those of what it points to.
 * @example
 * ```ts
 * await using file = await tempFile();
 * await writeText(file.path, "hello");
 * const info = await stat(file.path);
 * console.log(info.size); // 5
 * ```
 */
export async function stat(path: string | URL): Promise<FileInfo> {
  return await infoFrom(pathCall(STAT, pathOf(path)));
}

/**
 * The size, the dates and the type of a file; of a symbolic link, those of the link.
 * @example
 * ```ts
 * await using folder = await tempDir();
 * await symlink("target.txt", `${folder.path}/link`);
 * console.log((await lstat(`${folder.path}/link`)).kind); // symlink
 * ```
 */
export async function lstat(path: string | URL): Promise<FileInfo> {
  return await infoFrom(pathCall(LSTAT, pathOf(path)));
}

/**
 * Changes when a file was last read and last changed.
 * @example
 * ```ts
 * import { Timestamp } from "rt:time";
 * await using file = await tempFile();
 * const time = Timestamp.fromEpochSeconds(1_000);
 * await utimes(file.path, time, time);
 * console.log((await stat(file.path)).mtime.epochSeconds); // 1000
 * ```
 */
export async function utimes(path: string | URL, atime: Timestamp, mtime: Timestamp): Promise<
  void
> {
  const call = pathCall(SET_TIMES, pathOf(path)).number(atime.epochSeconds).number(nanosOf(atime));
  await done(call.number(mtime.epochSeconds).number(nanosOf(mtime)));
}
