// The calls of `rt:fs` to `crates/rt-std-fs`, whose `calls.rs` has the same numbers and says what each one takes.

import { Call } from "../lang/calls.ts";
import { startUnless } from "../net/aborts.ts";
import { errorOf, invalidPath } from "./errors.ts";
import { fsModule } from "./native.ts";

const WORKING_FOLDER: i64 = 0;
export const READ: i64 = 1;
export const WRITE: i64 = 2;
export const EXISTS: i64 = 3;
export const STAT: i64 = 4;
export const LSTAT: i64 = 5;
export const WALK: i64 = 6;
export const WALK_NEXT: i64 = 7;
export const WALK_END: i64 = 8;
export const MAKE_FOLDER: i64 = 9;
export const REMOVE: i64 = 10;
export const RENAME: i64 = 11;
export const COPY: i64 = 12;
export const MAKE_LINK: i64 = 13;
export const READ_LINK: i64 = 14;
export const REAL_PATH: i64 = 15;
export const SET_MODE: i64 = 16;
export const SET_OWNER: i64 = 17;
export const SET_TIMES: i64 = 18;
export const TEMPORARY_FOLDER: i64 = 19;
export const TEMPORARY_FILE: i64 = 20;
export const TEMPORARY_END: i64 = 21;
export const WATCH: i64 = 22;
export const WATCH_NEXT: i64 = 23;
export const WATCH_END: i64 = 24;
export const OPEN: i64 = 25;
export const HANDLE_READ: i64 = 26;
export const HANDLE_WRITE: i64 = 27;
export const HANDLE_READ_ALL: i64 = 28;
export const HANDLE_STAT: i64 = 29;
export const HANDLE_TRUNCATE: i64 = 30;
export const HANDLE_SYNC: i64 = 31;
export const HANDLE_CLOSE: i64 = 32;

/** The bits of `OpenHow` in `crates/rt-std-fs/src/handle.rs`. */
export const READS: i64 = 1;
export const WRITES: i64 = 2;
export const APPENDS: i64 = 4;
export const CREATES: i64 = 8;
export const EMPTIES: i64 = 16;
export const IS_NEW: i64 = 32;
export const IS_DIRECT: i64 = 64;

/** What the operations take for an integer that was not given. */
export const NONE: i64 = -1;

const NUL = "\0";

export function fsCall(operation: i64): Call {
  return new Call(fsModule(), operation);
}

/** A call whose first argument is a path. */
export function pathCall(operation: i64, path: string): Call {
  return fsCall(operation).text(checked(path));
}

/** The same path, when the system can take it. */
export function checked(path: string): string {
  if (path === "" || path.includes(NUL)) {
    throw invalidPath();
  }
  return path;
}

/** Throws the error of a call that failed, which ends it. */
function succeed(call: Call): void {
  if (call.hasFailed) {
    const error = errorOf(call);
    call.end();
    throw error;
  }
}

/** Runs a call whose answer the caller reads and ends, unless `signal` stops it. */
export async function answered(call: Call, signal?: AbortSignal): Promise<Call> {
  await startUnless(call, signal);
  succeed(call);
  return call;
}

/** Runs a call that gives nothing. */
export async function done(call: Call): Promise<void> {
  await call.start();
  succeed(call);
  call.end();
}

/** Runs a call that gives an integer. */
export async function numberFrom(call: Call, signal?: AbortSignal): Promise<i64> {
  await answered(call, signal);
  const value = call.numberAt(0);
  call.end();
  return value;
}

/** Runs a call that gives a text. */
export async function textFrom(call: Call): Promise<string> {
  await answered(call);
  const value = call.textAt(0);
  call.end();
  return value;
}

/** Runs a call that never waits and gives nothing that matters. */
export function endNow(call: Call): void {
  call.now();
  call.end();
}

export function workingFolder(): string {
  const call = fsCall(WORKING_FOLDER);
  call.now();
  succeed(call);
  const folder = call.textAt(0);
  call.end();
  return folder;
}
