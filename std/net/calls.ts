// The calls of `rt:net` to `crates/rt-std-net`, whose `calls.rs` has the same numbers and says what each one takes.

import { Call } from "../lang/calls.ts";
import type { Duration } from "../time/duration.ts";
import { startUnless } from "./aborts.ts";
import { errorOf } from "./errors.ts";
import { netModule, wrapped } from "./native.ts";

export const CONNECT: i64 = 0;
export const CONNECT_UNIX: i64 = 1;
export const READ: i64 = 2;
export const WRITE: i64 = 3;
export const CLOSE: i64 = 4;
export const ACCEPT: i64 = 5;
export const SEND: i64 = 6;
export const RECEIVE: i64 = 7;
export const CONNECT_DATAGRAMS: i64 = 8;
export const LOOKUP: i64 = 9;
export const RESOLVE: i64 = 10;
export const REVERSE: i64 = 11;
export const LISTEN: i64 = 12;
export const LISTEN_UNIX: i64 = 13;
export const CLOSE_LISTENER: i64 = 14;
export const SHUTDOWN: i64 = 15;
export const SET_NO_DELAY: i64 = 16;
export const SET_KEEP_ALIVE: i64 = 17;
export const BIND: i64 = 18;
export const SET_MEMBER: i64 = 19;
export const SET_BROADCAST: i64 = 20;
export const SET_TTL: i64 = 21;
export const CLOSE_DATAGRAMS: i64 = 22;
export const CONNECT_TLS: i64 = 23;
export const UPGRADE: i64 = 24;
export const ACCEPT_TLS: i64 = 25;
export const NEW_SERVER: i64 = 26;
export const RELOAD: i64 = 27;
export const STOP_WRITES: i64 = 28;

/** What the operations take for a number that was not given. */
export const NONE: i64 = -1;

/** An end of a connection. */
export interface SocketAddr {
  address: string;
  port: i32;
  family: 4 | 6 | "unix";
}

export function netCall(operation: i64): Call {
  return new Call(netModule(), operation);
}

export function whole(value: i32): i64 {
  return wrapped<i32, i64>(value);
}

/** What the operations take for a time. One below zero has passed already. */
export function nanosOf(time: Duration | null | undefined): i64 {
  if (time === undefined || time === null) {
    return NONE;
  }
  return time.isNegative() ? 0 : time.totalNanos;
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

/** Runs a call that gives texts. */
export async function textsFrom(call: Call): Promise<string[]> {
  await answered(call);
  const texts = call.texts();
  call.end();
  return texts;
}

/** Runs a call that never waits, whose answer the caller reads and ends. */
export function answeredNow(call: Call): Call {
  call.now();
  succeed(call);
  return call;
}

/** Runs a call that never waits and gives nothing. */
export function doneNow(call: Call): void {
  answeredNow(call).end();
}

/** The place of an answer whose port and family are at `number`, and its address at `text`. */
export function addressAt(call: Call, number: i64, text: i64): SocketAddr {
  const family = call.numberAt(number + 1);
  const port = wrapped<i64, i32>(call.numberAt(number));
  return { address: call.textAt(text), port, family: family === 4 ? 4 : family === 6 ? 6 : "unix" };
}
