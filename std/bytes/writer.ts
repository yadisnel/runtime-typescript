// `Writer` (024): the values of a binary format, one after another in a buffer that grows.

import { type Bytes, bytesOver, grownRoom, MAX_BYTES, partOfAny, zeros } from "./bytes.ts";
import { checkCount, checkInteger } from "./errors.ts";
import {
  type Handle,
  bytesCopy,
  bytesInText,
  bytesPutText,
  bytesWrite,
  wrapped,
} from "./native.ts";

/**
 * Writes the values of a binary format.
 * @example
 * ```ts
 * const writer = new Writer();
 * writer.u16be(3);
 * writer.text("abc");
 * console.log(writer.finish().toHex()); // 0003616263
 * ```
 */
export class Writer {
  #bytes: Handle;
  #length: i64 = 0;
  #room: i64;

  constructor(capacity: i64 = 0) {
    checkCount(capacity, MAX_BYTES);
    this.#bytes = zeros(capacity);
    this.#room = capacity;
  }

  get length(): i64 {
    return this.#length;
  }

  u8(v: u8): void {
    const at = this.#add(1);
    bytesWrite<1, u8>(this.#bytes, at, v, false);
  }

  i8(v: i32): void {
    checkInteger(v, -128, 127, "i8");
    const at = this.#add(1);
    bytesWrite<0, i32>(this.#bytes, at, v, false);
  }

  u16le(v: u32): void {
    checkInteger(v, 0, 65535, "u16");
    const at = this.#add(2);
    bytesWrite<4, u32>(this.#bytes, at, v, false);
  }

  u16be(v: u32): void {
    checkInteger(v, 0, 65535, "u16");
    const at = this.#add(2);
    bytesWrite<4, u32>(this.#bytes, at, v, true);
  }

  i16le(v: i32): void {
    checkInteger(v, -32768, 32767, "i16");
    const at = this.#add(2);
    bytesWrite<3, i32>(this.#bytes, at, v, false);
  }

  i16be(v: i32): void {
    checkInteger(v, -32768, 32767, "i16");
    const at = this.#add(2);
    bytesWrite<3, i32>(this.#bytes, at, v, true);
  }

  u32le(v: u32): void {
    const at = this.#add(4);
    bytesWrite<6, u32>(this.#bytes, at, v, false);
  }

  u32be(v: u32): void {
    const at = this.#add(4);
    bytesWrite<6, u32>(this.#bytes, at, v, true);
  }

  i32le(v: i32): void {
    const at = this.#add(4);
    bytesWrite<5, i32>(this.#bytes, at, v, false);
  }

  i32be(v: i32): void {
    const at = this.#add(4);
    bytesWrite<5, i32>(this.#bytes, at, v, true);
  }

  u64le(v: u64): void {
    const at = this.#add(8);
    bytesWrite<11, u64>(this.#bytes, at, v, false);
  }

  u64be(v: u64): void {
    const at = this.#add(8);
    bytesWrite<11, u64>(this.#bytes, at, v, true);
  }

  i64le(v: i64): void {
    const at = this.#add(8);
    bytesWrite<10, i64>(this.#bytes, at, v, false);
  }

  i64be(v: i64): void {
    const at = this.#add(8);
    bytesWrite<10, i64>(this.#bytes, at, v, true);
  }

  f32le(v: f32): void {
    const at = this.#add(4);
    bytesWrite<8, f32>(this.#bytes, at, v, false);
  }

  f32be(v: f32): void {
    const at = this.#add(4);
    bytesWrite<8, f32>(this.#bytes, at, v, true);
  }

  f64le(v: f64): void {
    const at = this.#add(8);
    bytesWrite<9, f64>(this.#bytes, at, v, false);
  }

  f64be(v: f64): void {
    const at = this.#add(8);
    bytesWrite<9, f64>(this.#bytes, at, v, true);
  }

  /** An integer in LEB128, of up to ten bytes. */
  varU64(v: u64): void {
    let rest = v;
    while (rest > 127) {
      this.u8(wrapped<u64, u8>((rest & 127) | 128));
      rest >>= 7;
    }
    this.u8(wrapped<u64, u8>(rest));
  }

  /** An integer in zig-zag LEB128, short for the ones near 0. */
  varI64(v: i64): void {
    this.varU64(wrapped<i64, u64>((v << 1) ^ (v >> 63)));
  }

  /** Adds a copy of `b`. */
  bytes(b: Bytes | Uint8Array): void {
    const part = partOfAny(b);
    const at = this.#add(part.length);
    bytesCopy(this.#bytes, at, part.bytes, part.start, part.length);
  }

  /** Adds the UTF-8 of `s` and gives how many bytes it has. */
  text(s: string): i64 {
    const length = bytesInText(s);
    const at = this.#add(length);
    bytesPutText(this.#bytes, at, s);
    return length;
  }

  /** What it has written, without a copy; the writer is left empty. */
  finish(): Bytes {
    const out = bytesOver({ bytes: this.#bytes, start: 0, length: this.#length });
    this.#bytes = zeros(0);
    this.#length = 0;
    this.#room = 0;
    return out;
  }

  /** Makes room for `count` bytes at the end and gives the place of the first. */
  #add(count: i64): i64 {
    const at = this.#length;
    const asked = at + count;
    if (asked > this.#room) {
      const room = grownRoom(asked, this.#room);
      const bytes = zeros(room);
      bytesCopy(bytes, 0, this.#bytes, 0, at);
      this.#bytes = bytes;
      this.#room = room;
    }
    this.#length = asked;
    return at;
  }
}
