// The calls of `rt:sql` to `crates/rt-std-sql`, whose `calls.rs` has the same numbers and says what each one takes.

import { Call } from "../lang/calls.ts";
import { i32 } from "../num/convert.ts";
import { throwIfLeft } from "../web/left.ts";
import { SqlError } from "./errors.ts";
import { sqlModule } from "./native.ts";

export const OPEN_FILE: i64 = 0;
export const ACQUIRE: i64 = 1;
export const RELEASE: i64 = 2;
export const DISCARD: i64 = 3;
export const CANCEL: i64 = 4;
export const CLOSE: i64 = 5;
export const STATS: i64 = 6;
export const OPEN_SERVER: i64 = 7;
export const CONNECT: i64 = 20;
export const QUERY: i64 = 21;
export const SCRIPT: i64 = 22;
export const START: i64 = 23;
export const NEXT: i64 = 24;
export const END: i64 = 25;
export const BACKUP: i64 = 26;
export const COPY_IN: i64 = 27;
export const SEND_ROWS: i64 = 28;
export const END_COPY: i64 = 29;
export const COPY_OUT: i64 = 30;
export const COPIED_ROWS: i64 = 31;
export const NOTIFIED: i64 = 32;
export const LEAVE: i64 = 33;
export const WAIT: i64 = 34;

const CODE: i64 = 0;
const MESSAGE: i64 = 1;
const SQL_STATE: i64 = 2;
const CONSTRAINT: i64 = 3;
const DETAIL: i64 = 4;

export function sqlCall(operation: i64): Call {
  return new Call(sqlModule(), operation);
}

function given(text: string): string | undefined {
  return text === "" ? undefined : text;
}

function errorOf(call: Call): SqlError {
  const position = i32(call.numberAt(0));
  // A call that the end of the program stopped has no answer.
  const code = given(call.textAt(CODE)) ?? "ERR_SQL_CONNECTION";
  return new SqlError(given(call.textAt(MESSAGE)) ?? "the connection was closed", code, {
    sqlState: given(call.textAt(SQL_STATE)),
    constraint: given(call.textAt(CONSTRAINT)),
    detail: given(call.textAt(DETAIL)),
    position: position === 0 ? undefined : position,
  });
}

/** Throws the error of a call that failed, which ends it. */
function succeed(call: Call): Call {
  if (call.hasFailed) {
    throwIfLeft(call);
    const error = errorOf(call);
    call.end();
    throw error;
  }
  return call;
}

/** Runs a call that never waits. The caller ends it. */
export function answeredNow(call: Call): Call {
  call.now();
  return succeed(call);
}

/** Runs a call whose answer the caller reads and ends. */
export async function answered(call: Call): Promise<Call> {
  await call.start();
  return succeed(call);
}
