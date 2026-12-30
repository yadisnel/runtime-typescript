// The calls of `rt:nats` to `crates/rt-std-nats`, whose `calls.rs` has the same numbers and says what each one takes.
import { Bytes, bytesOver, partOfAny } from "../bytes/bytes.ts";
import { Call } from "../lang/calls.ts";
import { wholeOf } from "../net/native.ts";
import { throwIfLeft } from "../web/left.ts";
import { NatsError } from "./errors.ts";
import { natsModule } from "./native.ts";

export const CONNECT: i64 = 0;
export const REQUEST: i64 = 1;
export const NEXT: i64 = 2;
export const FLUSH: i64 = 3;
export const DRAIN: i64 = 4;
export const STORE: i64 = 5;
export const ADD_STREAM: i64 = 6;
export const ADD_CONSUMER: i64 = 7;
export const PULL: i64 = 8;
export const BUCKET: i64 = 9;
export const GET: i64 = 10;
export const PUT: i64 = 11;
export const WATCH: i64 = 12;
export const CHANGE: i64 = 13;
export const PUBLISH: i64 = 14;
export const SUBSCRIBE: i64 = 15;
export const UNSUBSCRIBE: i64 = 16;
export const LOOP: i64 = 17;
export const END_LOOP: i64 = 18;
export const CLOSE: i64 = 19;
export const REPLACE: i64 = 20;

/** What an operation takes for a number that the program did not give. */
export const NONE: i64 = -1;

/** The numbers and the texts of a message before those of its headers. */
const NUMBERS: i64 = 3;
const TEXTS: i64 = 2;

export function natsCall(operation: i64): Call {
  return new Call(natsModule(), operation);
}

/** Throws the error of a call that failed, which ends it. */
function succeed(call: Call): void {
  if (call.hasFailed) {
    throwIfLeft(call);
    const error = new NatsError(call.textAt(0), call.textAt(1));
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

/** Runs a call that gives nothing. */
export async function done(call: Call): Promise<void> {
  (await answered(call)).end();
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

export function putData(call: Call, data: string | Bytes): Call {
  return call.bytes(partOfAny(typeof data === "string" ? Bytes.from(data) : data));
}

export function putHeaders(call: Call, headers: Headers | undefined): Call {
  const all = headers === undefined ? [] : [...headers];
  call.number(wholeOf(all.length));
  for (const [name, value] of all) {
    call.text(name).text(value);
  }
  return call;
}

/** The bytes of an answer, whose length is at `place`. */
export function dataAt(call: Call, place: i64): Bytes {
  const length = call.numberAt(place);
  return length === 0 ? Bytes.empty() : bytesOver({ bytes: call.bytesAt(0), start: 0, length });
}

/** What every message has. */
export interface Received {
  subject: string;
  reply: string | null;
  headers: Headers;
  data: Bytes;
}

/** Reads a message, and leaves the rest of the numbers after `NUMBERS`. */
export function receivedFrom(call: Call): Received {
  const headers = new Headers();
  const count = call.numberAt(2);
  for (let at: i64 = 0; at < count; at += 1) {
    headers.append(call.textAt(TEXTS + 2 * at), call.textAt(TEXTS + 2 * at + 1));
  }
  const reply = call.textAt(1);
  return {
    subject: call.textAt(0),
    reply: reply === "" ? null : reply,
    headers,
    data: dataAt(call, 1),
  };
}

/** The number at `place` after those of a message. */
export function numberAfter(call: Call, place: i64): i64 {
  return call.numberAt(NUMBERS + place);
}
