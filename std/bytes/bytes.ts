// `Bytes` (024): bytes that do not change, a part of an array that other values share.

import { checkCount, checkPlace } from "./errors.ts";
import {
  type Handle,
  bytesCompare,
  bytesCopy,
  bytesInText,
  bytesIndexOf,
  bytesIndexOfByte,
  bytesNew,
  bytesOf,
  bytesOfList,
  bytesProtect,
  bytesPutText,
  bytesRead,
  bytesResize,
  bytesSame,
  bytesShare,
  bytesToBase64,
  bytesToHex,
  bytesToText,
  numberOf,
  wholeOf,
} from "./native.ts";

/** The bytes that a buffer has at most, 2^48. */
export const MAX_BYTES: i64 = 281474976710656;
/** The room that the first byte makes in a buffer without any. */
const FIRST_ROOM: i64 = 64;

/** `length` bytes of `bytes` from the place `start` on. */
interface Part {
  readonly bytes: Handle;
  readonly start: i64;
  readonly length: i64;
}

/** The position that `place` names among `length` bytes, a negative one counted from the end. */
function position(place: i64, length: i64): i64 {
  if (place < 0) {
    return place < -length ? 0 : length + place;
  }
  return place < length ? place : length;
}

/** `length` bytes of 0. */
export function zeros(length: i64): Handle {
  const bytes = bytesNew(length);
  bytesResize(bytes, length);
  return bytes;
}

/** The room of a buffer that had `room` bytes and needs `asked`: at least twice as much. */
export function grownRoom(asked: i64, room: i64): i64 {
  checkCount(asked, MAX_BYTES);
  const doubled = room < FIRST_ROOM ? FIRST_ROOM : room * 2;
  return asked > doubled ? asked : doubled;
}

/** A `Bytes` over a part of an array, and the part that one is: only `Bytes` can give them. */
let made: (part: Part) => Bytes;
let partOf: (bytes: Bytes) => Part;

/** The `Bytes` of a part of an array, which nobody writes any more. */
export function bytesOver(part: Part): Bytes {
  return made(part);
}

/** The bytes of an array or of a `Bytes`, where they are. */
export function partOfAny(source: Bytes | Uint8Array): Part {
  if (source instanceof Bytes) {
    return partOf(source);
  }
  return {
    bytes: bytesOf(source),
    start: wholeOf(source.byteOffset),
    length: wholeOf(source.length),
  };
}

/** A copy of a part of an array. */
function copied(part: Part): Bytes {
  const bytes = zeros(part.length);
  bytesCopy(bytes, 0, part.bytes, part.start, part.length);
  return made({ bytes, start: 0, length: part.length });
}

/**
 * Immutable bytes, which share their memory with the values they come from.
 * @example
 * ```ts
 * const line = Bytes.from("GET /users");
 * const [method, path] = line.split(0x20);
 * console.log(method?.toText()); // GET
 * console.log(path?.length); // 6
 * console.log(line.startsWith(Bytes.from("GET"))); // true
 * ```
 */
export class Bytes {
  readonly #bytes: Handle;
  readonly #start: i64;
  readonly #length: i64;

  static {
    made = (part) => new Bytes(part.bytes, part.start, part.length);
    partOf = (bytes) => ({ bytes: bytes.#bytes, start: bytes.#start, length: bytes.#length });
  }

  private constructor(bytes: Handle, start: i64, length: i64) {
    this.#bytes = bytes;
    this.#start = start;
    this.#length = length;
  }

  /** A copy of `src`; a text gives its UTF-8. */
  static from(src: Uint8Array | ArrayBuffer | string | readonly u8[]): Bytes {
    if (typeof src === "string") {
      const length = bytesInText(src);
      const bytes = zeros(length);
      bytesPutText(bytes, 0, src);
      return new Bytes(bytes, 0, length);
    }
    if (src instanceof Uint8Array) {
      return copied(partOfAny(src));
    }
    if (src instanceof ArrayBuffer) {
      return copied(partOfAny(new Uint8Array(src)));
    }
    return copied({ bytes: bytesOfList(src), start: 0, length: wholeOf(src.length) });
  }

  /** The bytes of `src` without a copy: nobody may write them afterwards. */
  static view(src: Uint8Array): Bytes {
    const part = partOfAny(src);
    bytesProtect(part.bytes);
    return new Bytes(part.bytes, part.start, part.length);
  }

  static concat(parts: readonly Bytes[]): Bytes {
    let length: i64 = 0;
    for (const part of parts) {
      length += part.#length;
    }
    const bytes = zeros(length);
    let place: i64 = 0;
    for (const part of parts) {
      bytesCopy(bytes, place, part.#bytes, part.#start, part.#length);
      place += part.#length;
    }
    return new Bytes(bytes, 0, length);
  }

  static empty(): Bytes {
    return new Bytes(bytesNew(0), 0, 0);
  }

  get length(): i64 {
    return this.#length;
  }

  get #end(): i64 {
    return this.#start + this.#length;
  }

  at(i: i64): u8 {
    checkPlace(i, this.#length);
    return bytesRead<1, u8>(this.#bytes, this.#start + i, false);
  }

  /** The bytes from `start` to `end`, without a copy. A negative position counts from the end. */
  slice(start: i64 = 0, end: i64 = this.#length): Bytes {
    const first = position(start, this.#length);
    const last = position(end, this.#length);
    return new Bytes(this.#bytes, this.#start + first, last > first ? last - first : 0);
  }

  equals(o: Bytes): boolean {
    return this.#length === o.#length && this.compare(o) === 0;
  }

  /** -1, 0 or 1, as these bytes go before `o`, are the same or go after. */
  compare(o: Bytes): i32 {
    return bytesCompare(this.#bytes, this.#start, this.#end, o.#bytes, o.#start, o.#end);
  }

  /** The first place of `needle` from `from` on, or -1. */
  indexOf(needle: Bytes | u8, from: i64 = 0): i64 {
    const first = this.#start + position(from, this.#length);
    const found = needle instanceof Bytes
      ? bytesIndexOf(this.#bytes, first, this.#end, needle.#bytes, needle.#start, needle.#end)
      : bytesIndexOfByte(this.#bytes, first, this.#end, needle);
    return found < 0 ? -1 : found - this.#start;
  }

  startsWith(p: Bytes): boolean {
    return p.#length <= this.#length && this.slice(0, p.#length).equals(p);
  }

  endsWith(p: Bytes): boolean {
    return p.#length <= this.#length && this.slice(this.#length - p.#length).equals(p);
  }

  /** The parts between each `sep`, without a copy; one for each byte when `sep` is empty. */
  split(sep: u8 | Bytes): Bytes[] {
    const parts: Bytes[] = [];
    const width = sep instanceof Bytes ? sep.#length : 1;
    if (width === 0) {
      for (let at: i64 = 0; at < this.#length; at += 1) {
        parts.push(this.slice(at, at + 1));
      }
      return parts;
    }
    let start: i64 = 0;
    for (let at = this.indexOf(sep); at >= 0; at = this.indexOf(sep, start)) {
      parts.push(this.slice(start, at));
      start = at + width;
    }
    parts.push(this.slice(start));
    return parts;
  }

  /** A copy of the bytes. */
  toUint8Array(): Uint8Array<ArrayBuffer> {
    const out = new Uint8Array(numberOf(this.#length));
    bytesCopy(bytesOf(out), 0, this.#bytes, this.#start, this.#length);
    return out;
  }

  /** An array over the same bytes, which nobody may write. */
  asUint8Array(): Readonly<Uint8Array> {
    const buffer = new ArrayBuffer(0);
    bytesProtect(this.#bytes);
    bytesShare(buffer, this.#bytes);
    return new Uint8Array(buffer, numberOf(this.#start), numberOf(this.#length));
  }

  /** The text of UTF-8 bytes, with U+FFFD for what is not UTF-8, or an error when `fatal`. */
  toText(fatal: boolean = false): string {
    return bytesToText(this.#bytes, this.#start, this.#end, fatal);
  }

  toHex(): string {
    return bytesToHex(this.#bytes, this.#start, this.#end);
  }

  /** Base64 with its padding, or the alphabet for URLs without it. */
  toBase64(url: boolean = false): string {
    return bytesToBase64(this.#bytes, this.#start, this.#end, url, !url);
  }
}

/**
 * Whether `a` and `b` have the same bytes, in a time that depends only on their lengths.
 * @example
 * ```ts
 * const given = Bytes.from("a1b2");
 * console.log(constantTimeEquals(given, Bytes.from("a1b2"))); // true
 * console.log(constantTimeEquals(given, Bytes.from("a1b3"))); // false
 * ```
 */
export function constantTimeEquals(a: Bytes | Uint8Array, b: Bytes | Uint8Array): boolean {
  const one = partOfAny(a);
  const other = partOfAny(b);
  return (
    one.length === other.length &&
    bytesSame(one.bytes, one.start, other.bytes, other.start, one.length)
  );
}
