// The calls of `rt:storage` to `crates/rt-std-storage`, whose `calls.rs` has the same numbers and says what each one takes.
import { Call } from "../lang/calls.ts";
import { StorageError } from "./errors.ts";
import { storageModule } from "./native.ts";

export const PROBE: i64 = 0;
export const TRANSFORM: i64 = 1;
export const OPEN_REMOTE: i64 = 2;
export const OPEN_LOCAL: i64 = 3;
export const PUT: i64 = 4;
export const WRITE: i64 = 5;
export const FINISH: i64 = 6;
export const CANCEL: i64 = 7;
export const GET: i64 = 8;
export const READ: i64 = 9;
export const LEAVE: i64 = 10;
export const HEAD: i64 = 11;
export const DELETE: i64 = 12;
export const LIST: i64 = 13;
export const COPY: i64 = 14;
export const PRESIGN_GET: i64 = 15;
export const PRESIGN_PUT: i64 = 16;
export const PRESIGN_POST: i64 = 17;
export const ADMIT: i64 = 18;
export const ADMIT_FORM: i64 = 19;
/** What an operation takes for a number that nobody gave. */
export const NONE: i64 = -1;

export function storageCall(operation: i64): Call {
  return new Call(storageModule(), operation);
}

function checked(call: Call): Call {
  if (call.hasFailed) {
    const error = new StorageError(call.textAt(0), call.textAt(1));
    call.end();
    throw error;
  }
  return call;
}

/** Runs a call whose answer the caller reads and ends, and throws its error. */
export async function answered(call: Call): Promise<Call> {
  await call.start();
  return checked(call);
}

/** The same for an operation that never waits. */
export function answeredNow(call: Call): Call {
  call.now();
  return checked(call);
}
