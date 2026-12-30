// `Reader` (024): the values of a binary format, one after another. A read past the end leaves the position as it was.

import { type Bytes, bytesOver, partOfAny } from "./bytes.ts";
import { checkCount, pastEnd, tooLarge } from "./errors.ts";
import { bytesRead, bytesToText, type Handle, wrapped } from "./native.ts";

/** The bits of a value that each byte of LEB128 has. */
const GROUP: i32 = 7;
/** The place of the only bit of a `u64` that the tenth byte of LEB128 has. */
const LAST_SHIFT: i32 = 63;

/**
 * Reads the values of a binary format from a `Bytes`.
 * @example
 * ```ts
 * const reader = new Reader(Bytes.from([0, 3, 97, 98, 99]));
 * const length = reader.u16be();
 * console.log(reader.text(length)); // abc
 * console.log(reader.remaining); // 0
 * ```
 */
export class Reader {
  readonly #bytes: Handle;
  readonly #start: i64;
  readonly #end: i64;
  /** The place of the next byte in `#bytes`. */
  #at: i64;

  constructor(src: Bytes) {
    const part = partOfAny(src);
    this.#bytes = part.bytes;
    this.#start = part.start;
    this.#end = part.start + part.length;
    this.#at = part.start;
  }

  get remaining(): i64 {
    return this.#end - this.#at;
  }

  get position(): i64 {
    return this.#at - this.#start;
  }

  set position(place: i64) {
    checkCount(place, this.#end - this.#start);
    this.#at = this.#start + place;
  }

  u8(): u8 {
    return bytesRead<1, u8>(this.#bytes, this.#take(1), false);
  }

  i8(): i32 {
    return bytesRead<0, i32>(this.#bytes, this.#take(1), false);
  }

  u16le(): u32 {
    return bytesRead<4, u32>(this.#bytes, this.#take(2), false);
  }

  u16be(): u32 {
    return bytesRead<4, u32>(this.#bytes, this.#take(2), true);
  }

  i16le(): i32 {
    return bytesRead<3, i32>(this.#bytes, this.#take(2), false);
  }

  i16be(): i32 {
    return bytesRead<3, i32>(this.#bytes, this.#take(2), true);
  }

  u32le(): u32 {
    return bytesRead<6, u32>(this.#bytes, this.#take(4), false);
  }

  u32be(): u32 {
    return bytesRead<6, u32>(this.#bytes, this.#take(4), true);
  }

  i32le(): i32 {
    return bytesRead<5, i32>(this.#bytes, this.#take(4), false);
  }

  i32be(): i32 {
    return bytesRead<5, i32>(this.#bytes, this.#take(4), true);
  }

  u64le(): u64 {
    return bytesRead<11, u64>(this.#bytes, this.#take(8), false);
  }

  u64be(): u64 {
    return bytesRead<11, u64>(this.#bytes, this.#take(8), true);
  }

  i64le(): i64 {
    return bytesRead<10, i64>(this.#bytes, this.#take(8), false);
  }

  i64be(): i64 {
    return bytesRead<10, i64>(this.#bytes, this.#take(8), true);
  }

  f32le(): f32 {
    return bytesRead<8, f32>(this.#bytes, this.#take(4), false);
  }

  f32be(): f32 {
    return bytesRead<8, f32>(this.#bytes, this.#take(4), true);
  }

  f64le(): f64 {
    return bytesRead<9, f64>(this.#bytes, this.#take(8), false);
  }

  f64be(): f64 {
    return bytesRead<9, f64>(this.#bytes, this.#take(8), true);
  }

  /** An integer in LEB128. */
  varU64(): u64 {
    let value: u64 = 0;
    let at = this.#at;
    for (let shift: i32 = 0;; shift += GROUP) {
      if (at >= this.#end) {
        throw pastEnd(at - this.#at + 1, this.remaining);
      }
      const byte = bytesRead<1, u8>(this.#bytes, at, false);
      at += 1;
      if (shift === LAST_SHIFT && byte > 1) {
        throw tooLarge("u64");
      }
      value |= wrapped<u8, u64>(byte & 127) << shift;
      if (byte < 128) {
        this.#at = at;
        return value;
      }
    }
  }

  /** An integer in zig-zag LEB128. */
  varI64(): i64 {
    const bits = this.varU64();
    return wrapped<u64, i64>(bits >> 1) ^ -wrapped<u64, i64>(bits & 1);
  }

  /** The next `n` bytes, without a copy. */
  bytes(n: i64): Bytes {
    return bytesOver({ bytes: this.#bytes, start: this.#take(n), length: n });
  }

  /** The text of the next `n` bytes of UTF-8, with U+FFFD for what is not UTF-8. */
  text(n: i64): string {
    const start = this.#take(n);
    return bytesToText(this.#bytes, start, start + n, false);
  }

  skip(n: i64): void {
    this.#take(n);
  }

  /** The place of the next `count` bytes, which it goes past. */
  #take(count: i64): i64 {
    const at = this.#at;
    const left = this.#end - at;
    if (count > left) {
      throw pastEnd(count, left);
    }
    checkCount(count, left);
    this.#at = at + count;
    return at;
  }
}
