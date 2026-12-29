// The calls of `rt:storage` to `crates/rt-std-storage`, whose `calls.rs` has the same numbers and says what each one takes.
import { Call } from "../lang/calls.ts";
import { StorageError } from "./errors.ts";
import { storageModule } from "./native.ts";

export const PROBE: i64 = 0;
export const TRANSFORM: i64 = 1;

export function storageCall(operation: i64): Call {
  return new Call(storageModule(), operation);
}

/** Runs a call whose answer the caller reads and ends, and throws its error. */
export async function answered(call: Call): Promise<Call> {
  await call.start();
  if (call.hasFailed) {
    const error = new StorageError(call.textAt(0), call.textAt(1));
    call.end();
    throw error;
  }
  return call;
}
