// An encoder of a content coding of HTTP, which `crates/rt-std-http/src/compress.rs` runs.
import { Call } from "../lang/calls.ts";
import type { Uint8Array } from "../lang/typed_arrays.ts";
import { FinalizationRegistry } from "../lang/weak.ts";
import { bytesFrom, done, withBytes } from "./call_bytes.ts";
import { requestModule } from "./native.ts";

const ENCODE: i64 = 12;
const SQUEEZE: i64 = 13;
const LEAVE: i64 = 14;
/** What goes after a chunk: another one soon, one that may take long, or nothing. */
export const WAIT: i64 = 0;
export const FLUSH: i64 = 1;
export const END: i64 = 2;

/** The codings that compress a body. */
export type ContentEncoding = "br" | "gzip" | "zstd";

/** The calls of the module have the number of a request first. An encoder is of none. */
function callOf(operation: i64): Call {
  return new Call(requestModule(), operation).number(0);
}

function leave(id: i64): void {
  done(callOf(LEAVE).number(id));
}

/** Leaves the encoders whose program has left them before their end. */
const left = new FinalizationRegistry<i64>(leave);

export class Coding {
  readonly #id: i64;

  private constructor(id: i64) {
    this.#id = id;
    left.register(this, id);
  }

  static of(name: ContentEncoding, level: i32): Coding {
    return new Coding(done(callOf(ENCODE).number(level).text(name)));
  }

  /** The encoder `id`, which the server has begun. */
  static begun(id: i64): Coding {
    return new Coding(id);
  }

  /** Encodes `chunk`, and gives the bytes that are ready. `after` is one of the constants of this file. */
  give(chunk: Uint8Array, after: i64): Uint8Array {
    const call = withBytes(callOf(SQUEEZE).number(this.#id).number(after), chunk);
    call.now();
    const out = bytesFrom(call, call.numberAt(0));
    call.end();
    return out;
  }

  /** Forgets a body that nobody reads. */
  leave(): void {
    leave(this.#id);
  }
}
