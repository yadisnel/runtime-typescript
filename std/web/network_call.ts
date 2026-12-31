// The calls of `fetch` to the client of `crates/rt-std-http`, whose `client/calls.rs` has the same numbers and says what
// each one takes.
import { Call } from "../lang/calls.ts";
import type { AbortSignal } from "./abort.ts";
import { failure } from "./fetch.ts";
import { httpClientModule } from "./native.ts";

export const SEND: i64 = 0;
export const READ: i64 = 1;
export const NEW: i64 = 2;
export const LEAVE: i64 = 3;
export const OPEN_UPLOAD: i64 = 16;
export const SEND_PART: i64 = 17;
export const END_UPLOAD: i64 = 18;
export const LEAVE_UPLOAD: i64 = 19;
/** What the operations take for a number that was not given. */
export const NONE: i64 = -1;
/** The places of the texts of a failed answer. */
const MESSAGE: i64 = 0;
const CODE: i64 = 1;

export function clientCall(operation: i64): Call {
  return new Call(httpClientModule(), operation);
}

/** The error of a call that failed, which ends it. */
function errorOf(call: Call): TypeError {
  const cause = new Error(call.textAt(MESSAGE));
  cause.code = call.textAt(CODE);
  call.end();
  return failure(cause.message, cause);
}

/** Runs a call that `signal` stops. Whoever asks for it ends the call. */
export async function answered(call: Call, signal: AbortSignal): Promise<Call> {
  if (signal.aborted) {
    call.end();
    signal.throwIfAborted();
  }
  const forget = signal.onAbort$(() => call.cancel());
  await call.start();
  forget();
  if (!call.hasFailed) {
    return call;
  }
  const error = errorOf(call);
  signal.throwIfAborted();
  throw error;
}
