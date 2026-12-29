// The calls of `rt:mail` to `crates/rt-std-mail`, whose `calls.rs` has the same numbers and says what each one takes.
import { Call } from "../lang/calls.ts";
import { wrapped } from "../net/native.ts";
import { MailError } from "./errors.ts";
import { mailModule } from "./native.ts";

export const SEND: i64 = 0;
export const VERIFY: i64 = 1;
export const NEW: i64 = 2;
export const CLOSE: i64 = 3;
export const CHECK: i64 = 4;

export function mailCall(operation: i64): Call {
  return new Call(mailModule(), operation);
}

/** Throws the error of a call that failed, which ends it. */
function succeed(call: Call): void {
  if (call.hasFailed) {
    const status = wrapped<i64, i32>(call.numberAt(0));
    const error = new MailError(call.textAt(0), call.textAt(1), status);
    call.end();
    throw error;
  }
}

/** Runs a call whose answer the caller reads and ends. */
export async function answered(call: Call): Promise<Call> {
  await call.start();
  succeed(call);
  return call;
}

/** The same for a call that never waits. */
export function answeredNow(call: Call): Call {
  call.now();
  succeed(call);
  return call;
}
