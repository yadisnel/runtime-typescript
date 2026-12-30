// The calls of `rt:redis` to `crates/rt-std-redis`, whose `calls.rs` has the same numbers and says what each one takes.
import { Bytes, bytesOver, partOfAny } from "../bytes/bytes.ts";
import { Call } from "../lang/calls.ts";
import { wholeOf } from "../net/native.ts";
import { throwIfLeft } from "../web/left.ts";
import { RedisError } from "./errors.ts";
import { redisModule } from "./native.ts";

export const RUN: i64 = 0;
export const HOLD: i64 = 1;
export const SUBSCRIBE: i64 = 2;
export const NEXT: i64 = 3;
export const NEW: i64 = 4;
export const UNSUBSCRIBE: i64 = 5;
export const RELEASE: i64 = 6;
export const CLOSE: i64 = 7;

/** How the commands of a call go. */
export const ONE: i64 = 0;
export const SEVERAL: i64 = 1;
export const TRANSACTION: i64 = 2;
export const SCRIPT: i64 = 3;

/** A part of a command. */
export type Arg = string | Bytes;

/** What a server answers. A map is an array of pairs. An error is only among the replies of several commands. */
export type RespValue = null | boolean | i64 | f64 | string | Bytes | RedisError | RespValue[];

/** The kinds of the values of an answer, as in `answer.rs`. */
const NULL: i64 = 0;
const BOOLEAN: i64 = 1;
const INTEGER: i64 = 2;
const DOUBLE: i64 = 3;
const TEXT: i64 = 4;
const BYTES: i64 = 5;
const ARRAY: i64 = 6;
const MAP: i64 = 7;

const REPLY = "ERR_REDIS_REPLY";

export function redisCall(operation: i64): Call {
  return new Call(redisModule(), operation);
}

/** Throws the error of a call that failed, which ends it. */
function succeed(call: Call): void {
  if (call.hasFailed) {
    throwIfLeft(call);
    const error = new RedisError(call.textAt(0), call.textAt(1), call.textAt(2));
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

/** Adds how many commands there are, and the parts of each one after how many they are. */
export function putCommands(call: Call, commands: readonly Arg[][]): Call {
  call.number(wholeOf(commands.length));
  for (const command of commands) {
    call.number(wholeOf(command.length));
    for (const arg of command) {
      if (typeof arg === "string") {
        call.number(0).text(arg);
      } else {
        call.number(1).bytes(partOfAny(arg));
      }
    }
  }
  return call;
}

/** Reads the value of an answer. */
class Reader {
  readonly #call: Call;
  #number: i64 = 0;
  #text: i64 = 0;
  #bytes: i64 = 0;

  constructor(call: Call) {
    this.#call = call;
  }

  #nextNumber(): i64 {
    const value = this.#call.numberAt(this.#number);
    this.#number += 1;
    return value;
  }

  #nextText(): string {
    const value = this.#call.textAt(this.#text);
    this.#text += 1;
    return value;
  }

  #nextBytes(): Bytes {
    const length = this.#nextNumber();
    if (length === 0) {
      this.#bytes += 1;
      return Bytes.empty();
    }
    const bytes = this.#call.bytesAt(this.#bytes);
    this.#bytes += 1;
    return bytesOver({ bytes, start: 0, length });
  }

  #list(count: i64): RespValue[] {
    const values: RespValue[] = [];
    for (let at: i64 = 0; at < count; at += 1) {
      values.push(this.value());
    }
    return values;
  }

  #pairs(count: i64): RespValue[] {
    const values: RespValue[] = [];
    for (let at: i64 = 0; at < count; at += 1) {
      values.push(this.#list(2));
    }
    return values;
  }

  value(): RespValue {
    switch (this.#nextNumber()) {
      case NULL:
        return null;
      case BOOLEAN:
        return this.#nextNumber() !== 0;
      case INTEGER:
        return this.#nextNumber();
      case DOUBLE:
        return Number(this.#nextText());
      case TEXT:
        return this.#nextText();
      case BYTES:
        return this.#nextBytes();
      case ARRAY:
        return this.#list(this.#nextNumber());
      case MAP:
        return this.#pairs(this.#nextNumber());
      default: {
        const said = this.#nextText();
        return new RedisError(said, REPLY, said);
      }
    }
  }
}

/** The value of an answer, which ends its call. */
export function valueOf(call: Call): RespValue {
  const value = new Reader(call).value();
  call.end();
  return value;
}
