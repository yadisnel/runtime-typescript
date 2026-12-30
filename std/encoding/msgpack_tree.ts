// The value that some bytes of MessagePack are, before it is checked against a type: an integer that a `number` does not
// hold is a `bigint`, data are `Bytes` and an instant is a `Date`.

import type { Bytes } from "../bytes/bytes.ts";
import { Reader } from "../bytes/reader.ts";
import { i64 as toI64 } from "../num/convert.ts";
import { malformed } from "./errors.ts";
import { MOST_LEVELS } from "./msgpack_writer.ts";
import { objectOf } from "./objects.ts";

const INSTANT = -1;
const MILLISECONDS = 1000;
const NANOSECONDS = 1_000_000;
const GREATEST_NANOSECONDS = 999_999_999;
const WORD = 0x1_0000_0000;
const GREATEST_SAFE = 9_007_199_254_740_991;

function integerOf(value: i64 | u64): number | bigint {
  const near = Number(value);
  return Math.abs(near) <= GREATEST_SAFE ? near : BigInt(`${value}`);
}

/** Reads a value. */
export class Tree {
  readonly #from: Reader;
  #level = 0;

  constructor(bytes: Bytes) {
    this.#from = new Reader(bytes);
  }

  get position(): i64 {
    return this.#from.position;
  }

  isDone(): boolean {
    return this.#from.remaining === 0;
  }

  value(): unknown {
    const at = this.position;
    const code = this.#count(1);
    if (code < 0x80) {
      return code;
    }
    if (code < 0x90) {
      return this.#map(code - 0x80);
    }
    if (code < 0xa0) {
      return this.#list(code - 0x90);
    }
    if (code < 0xc0) {
      return this.#text(code - 0xa0);
    }
    if (code >= 0xe0) {
      return code - 0x100;
    }
    return code < 0xca || code >= 0xd4 ? this.#long(code, at) : this.#number(code);
  }

  #number(code: number): number | bigint {
    switch (code) {
      case 0xca:
        this.#need(4);
        return this.#from.f32be();
      case 0xcb:
        this.#need(8);
        return this.#from.f64be();
      case 0xcf:
        this.#need(8);
        return integerOf(this.#from.u64be());
      case 0xd0:
        this.#need(1);
        return this.#from.i8();
      case 0xd1:
        this.#need(2);
        return this.#from.i16be();
      case 0xd2:
        this.#need(4);
        return this.#from.i32be();
      case 0xd3:
        this.#need(8);
        return integerOf(this.#from.i64be());
      default:
        return this.#count(2 ** (code - 0xcc));
    }
  }

  /** The value of a code from 0xc0 to 0xc9 or from 0xd4 to 0xdf. */
  #long(code: number, at: i64): unknown {
    switch (code) {
      case 0xc0:
        return null;
      case 0xc2:
      case 0xc3:
        return code === 0xc3;
      case 0xc4:
      case 0xc5:
      case 0xc6:
        return this.#data(this.#count(2 ** (code - 0xc4)));
      case 0xc7:
      case 0xc8:
      case 0xc9:
        return this.#extension(this.#count(2 ** (code - 0xc7)), at);
      case 0xd9:
      case 0xda:
      case 0xdb:
        return this.#text(this.#count(2 ** (code - 0xd9)));
      case 0xdc:
      case 0xdd:
        return this.#list(this.#count(2 ** (code - 0xdb)));
      case 0xde:
      case 0xdf:
        return this.#map(this.#count(2 ** (code - 0xdd)));
      case 0xc1:
        throw malformed(`No value starts with the byte 0xc1, at position ${at}`, "ERR_MSGPACK");
      default:
        return this.#extension(2 ** (code - 0xd4), at);
    }
  }

  /** An integer without a sign in `width` bytes. */
  #count(width: number): number {
    this.#need(width);
    if (width === 1) {
      return this.#from.u8();
    }
    return width === 2 ? this.#from.u16be() : this.#from.u32be();
  }

  /** Throws unless there are `count` bytes more. */
  #need(count: number): void {
    if (Number(this.#from.remaining) < count) {
      throw malformed(`The bytes end inside a value, at position ${this.position}`, "ERR_MSGPACK");
    }
  }

  #data(length: number): Bytes {
    this.#need(length);
    return this.#from.bytes(toI64(length));
  }

  #text(length: number): string {
    const at = this.position;
    const bytes = this.#data(length);
    try {
      return bytes.toText(true);
    } catch {
      throw malformed(`A text is not UTF-8, at position ${at}`, "ERR_MSGPACK");
    }
  }

  #enter(): void {
    this.#level += 1;
    if (this.#level > MOST_LEVELS) {
      const message = `There are more than ${MOST_LEVELS} lists and maps inside each other, at position ${this.position}`;
      throw malformed(message, "ERR_MSGPACK");
    }
  }

  #list(count: number): unknown[] {
    // Each element has a byte at least.
    this.#need(count);
    this.#enter();
    const list: unknown[] = [];
    for (let at = 0; at < count; at += 1) {
      list.push(this.value());
    }
    this.#level -= 1;
    return list;
  }

  #map(count: number): unknown {
    this.#need(count * 2);
    this.#enter();
    const keys: string[] = [];
    const values: unknown[] = [];
    for (let at = 0; at < count; at += 1) {
      const place = this.position;
      const key = this.value();
      if (typeof key !== "string") {
        throw malformed(`A key is a text, at position ${place}`, "ERR_MSGPACK");
      }
      keys.push(key);
      values.push(this.value());
    }
    this.#level -= 1;
    return objectOf(keys, values);
  }

  #extension(length: number, at: i64): Date {
    this.#need(length + 1);
    const type = this.#from.i8();
    if (type !== INSTANT || ![4, 8, 12].includes(length)) {
      throw malformed(`There is an extension that is no instant, at position ${at}`, "ERR_MSGPACK");
    }
    let nanoseconds = 0;
    let seconds = 0;
    if (length === 12) {
      nanoseconds = this.#count(4);
      seconds = Number(this.#from.i64be());
    } else {
      const high = length === 8 ? this.#count(4) : 0;
      nanoseconds = Math.floor(high / 4);
      seconds = (high % 4) * WORD + this.#count(4);
    }
    const date = new Date(seconds * MILLISECONDS + Math.floor(nanoseconds / NANOSECONDS));
    if (nanoseconds > GREATEST_NANOSECONDS || Number.isNaN(date.getTime())) {
      throw malformed(`There is an instant that no date holds, at position ${at}`, "ERR_MSGPACK");
    }
    return date;
  }
}
