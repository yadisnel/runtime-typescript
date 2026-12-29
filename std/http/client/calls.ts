// The calls of the client to `crates/rt-std-http`, whose `client/calls.rs` has the same numbers and says what each one
// takes.
import { Call } from "../../lang/calls.ts";
import { httpClientModule } from "./native.ts";

export const SEND: i64 = 0;
export const READ: i64 = 1;
export const NEW: i64 = 2;
export const LEAVE: i64 = 3;
export const COUNT: i64 = 4;
export const CLOSE_IDLE: i64 = 5;
export const OPEN_EVENTS: i64 = 6;
export const NEXT_EVENT: i64 = 7;
export const LEAVE_EVENTS: i64 = 8;
export const CONNECT_SOCKET: i64 = 9;
export const NEXT_MESSAGE: i64 = 10;
export const SEND_MESSAGE: i64 = 11;
export const CLOSE_SOCKET: i64 = 12;
export const LEAVE_SOCKET: i64 = 14;
export const LAST_EVENT: i64 = 15;

export function clientCall(operation: i64): Call {
  return new Call(httpClientModule(), operation);
}
