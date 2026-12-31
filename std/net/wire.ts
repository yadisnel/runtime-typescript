// What the program does with an open connection, with TLS and without it.

import { Bytes, bytesOver, partOfAny } from "../bytes/bytes.ts";
import { bytesCopy } from "../bytes/native.ts";
import type { Call } from "../lang/calls.ts";
import type { Duration } from "../time/duration.ts";
import {
  answered,
  CLOSE,
  done,
  doneNow,
  nanosOf,
  netCall,
  READ,
  SET_KEEP_ALIVE,
  SET_NO_DELAY,
  SHUTDOWN,
  STOP_WRITES,
  WRITE,
} from "./calls.ts";

export type Side = "read" | "write" | "both";

function numberOfSide(how: Side): i64 {
  switch (how) {
    case "read":
      return 0;
    case "write":
      return 1;
    case "both":
      return 2;
  }
}

/** What a program does with a connection, by its number in the crate. */
export class Wire {
  readonly #id: i64;
  /** What arrived and did not fit in the array of a `read`. */
  #rest: Bytes | null = null;
  /** The end of the last `read` that was asked for, while it goes on. */
  #last: Promise<void> | null = null;

  constructor(id: i64) {
    this.#id = id;
  }

  /** The number, for whoever takes the connection. What was read and nobody took does not go with it. */
  get id(): i64 {
    this.#rest = null;
    return this.#id;
  }

  #call(operation: i64): Call {
    return netCall(operation).number(this.#id);
  }

  /** The next bytes that arrive, none at the end. */
  async #next(): Promise<Bytes | null> {
    const call = await answered(this.#call(READ));
    const length = call.numberAt(0);
    const data = length === 0 ? null : bytesOver({ bytes: call.bytesAt(0), start: 0, length });
    call.end();
    return data;
  }

  /** Reads after the calls before, since what one of them leaves is for the next. */
  async read(buf?: Uint8Array): Promise<Bytes | null> {
    const before = this.#last;
    const { promise, resolve } = Promise.withResolvers<void>();
    this.#last = promise;
    try {
      await before;
      return await this.#take(buf);
    } finally {
      if (this.#last === promise) {
        this.#last = null;
      }
      resolve();
    }
  }

  async #take(buf: Uint8Array | undefined): Promise<Bytes | null> {
    if (buf === undefined) {
      const rest = this.#rest;
      this.#rest = null;
      return rest ?? (await this.#next());
    }
    const room = partOfAny(buf);
    if (room.length === 0) {
      return Bytes.empty();
    }
    const data = this.#rest ?? (await this.#next());
    if (data === null) {
      return null;
    }
    const read = data.slice(0, room.length);
    this.#rest = read.length < data.length ? data.slice(read.length) : null;
    const from = partOfAny(read);
    bytesCopy(room.bytes, room.start, from.bytes, from.start, from.length);
    return read;
  }

  async write(data: Bytes | Uint8Array | string): Promise<void> {
    const bytes = typeof data === "string" ? Bytes.from(data) : data;
    await done(this.#call(WRITE).bytes(partOfAny(bytes)));
  }

  setNoDelay(on: boolean): void {
    doneNow(this.#call(SET_NO_DELAY).flag(on));
  }

  setKeepAlive(idle: Duration | null): void {
    doneNow(this.#call(SET_KEEP_ALIVE).number(nanosOf(idle)));
  }

  shutdown(how: Side): void {
    doneNow(this.#call(SHUTDOWN).number(numberOfSide(how)));
  }

  /** Makes the writes in progress fail: the other side may read no more. */
  stopWrites(): void {
    doneNow(this.#call(STOP_WRITES));
  }

  async close(): Promise<void> {
    await done(this.#call(CLOSE));
  }
}
