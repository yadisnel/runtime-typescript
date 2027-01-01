// `BytesMut`: bytes that grow. What `freeze` and `splitTo` give shares the array, so nothing before `#start` is
// written again.

import { type Bytes, bytesOver, grownRoom, MAX_BYTES, partOfAny, zeros } from "./bytes.ts";
import { checkCount, checkPlace } from "./errors.ts";
import { bytesCopy, bytesInText, bytesPutText, bytesWrite, type Handle } from "./native.ts";

/**
 * A growable buffer that becomes a `Bytes` without a copy.
 * @example
 * ```ts
 * const buffer = new BytesMut(16);
 * buffer.append("one,");
 * buffer.append("two");
 * console.log(buffer.splitTo(4).toText()); // one,
 * console.log(buffer.freeze().toText()); // two
 * ```
 */
export class BytesMut {
  #bytes: Handle;
  #start: i64 = 0;
  #length: i64 = 0;
  /** The bytes it has room for from `#start` on. */
  #room: i64;

  constructor(capacity: i64 = 0) {
    checkCount(capacity, MAX_BYTES);
    this.#bytes = zeros(capacity);
    this.#room = capacity;
  }

  get length(): i64 {
    return this.#length;
  }

  /** The bytes it can hold before it moves them. */
  get capacity(): i64 {
    return this.#room;
  }

  push(b: u8): void {
    const at = this.#add(1);
    bytesWrite<1, u8>(this.#bytes, at, b, false);
  }

  /** Adds a copy of `b`; a text gives its UTF-8. */
  append(b: Bytes | Uint8Array | string): void {
    if (typeof b === "string") {
      const place = this.#add(bytesInText(b));
      bytesPutText(this.#bytes, place, b);
      return;
    }
    const part = partOfAny(b);
    const at = this.#add(part.length);
    bytesCopy(this.#bytes, at, part.bytes, part.start, part.length);
  }

  /** Makes room for `n` bytes more. */
  reserve(n: i64): void {
    checkCount(n, MAX_BYTES - this.#length);
    if (this.#length + n > this.#room) {
      this.#move(this.#length + n);
    }
  }

  clear(): void {
    this.#length = 0;
  }

  /** Leaves the first `n` bytes, or all of them when there are fewer. */
  truncate(n: i64): void {
    checkCount(n, MAX_BYTES);
    if (n < this.#length) {
      this.#length = n;
    }
  }

  set(i: i64, b: u8): void {
    checkPlace(i, this.#length);
    bytesWrite<1, u8>(this.#bytes, this.#start + i, b, false);
  }

  /** A copy of the bytes, for the library. */
  static copyOf$(from: BytesMut): Bytes {
    const out = zeros(from.#length);
    bytesCopy(out, 0, from.#bytes, from.#start, from.#length);
    return bytesOver({ bytes: out, start: 0, length: from.#length });
  }

  /** All the bytes, without a copy; the buffer is left empty and without room. */
  freeze(): Bytes {
    const out = bytesOver({ bytes: this.#bytes, start: this.#start, length: this.#length });
    this.#bytes = zeros(0);
    this.#start = 0;
    this.#length = 0;
    this.#room = 0;
    return out;
  }

  /** The first `n` bytes, without a copy; the buffer keeps the others. */
  splitTo(n: i64): Bytes {
    checkCount(n, this.#length);
    const out = bytesOver({ bytes: this.#bytes, start: this.#start, length: n });
    this.#start += n;
    this.#length -= n;
    this.#room -= n;
    return out;
  }

  /** Makes room for `count` bytes at the end and gives the place of the first in the array. */
  #add(count: i64): i64 {
    const asked = this.#length + count;
    if (asked > this.#room) {
      this.#move(grownRoom(asked, this.#room));
    }
    const at = this.#start + this.#length;
    this.#length = asked;
    return at;
  }

  /** Puts the bytes in an array of their own with this room. */
  #move(room: i64): void {
    const bytes = zeros(room);
    bytesCopy(bytes, 0, this.#bytes, this.#start, this.#length);
    this.#bytes = bytes;
    this.#start = 0;
    this.#room = room;
  }
}
