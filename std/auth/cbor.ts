// CBOR (RFC 8949) as authenticators write it: with the lengths first, without tags, and with keys that are numbers or
// texts.

import { Bytes } from "../bytes/bytes.ts";
import { wholeOf } from "../bytes/native.ts";
import type { Reader } from "../bytes/reader.ts";

export type Cbor = number | string | boolean | null | Bytes | Cbor[] | CborMap;

export class CborMap {
  readonly #entries: [number | string, Cbor][];

  constructor(entries: [number | string, Cbor][]) {
    this.#entries = entries;
  }

  get(key: number | string): Cbor | undefined {
    return this.#entries.find((entry) => entry[0] === key)?.[1];
  }

  /** The bytes of `key`; null when it has something else or nothing. */
  bytes(key: number | string): Bytes | null {
    const value = this.get(key);
    return value instanceof Bytes ? value : null;
  }

  get size(): number {
    return this.#entries.length;
  }
}

/** More than any message of WebAuthn has. */
const DEEPEST = 8;
const LARGEST = 65_536;

function refused(message: string): SyntaxError {
  return new SyntaxError(message);
}

/** The number that follows the first byte: its size, or itself when it is small. */
function argument(reader: Reader, low: number): number {
  if (low < 24) {
    return low;
  }
  switch (low) {
    case 24:
      return reader.u8();
    case 25:
      return reader.u16be();
    case 26:
      return reader.u32be();
    default:
      throw refused("a length or a number that no authenticator writes");
  }
}

/** `count` when it may be what is left of the message. */
function sized(reader: Reader, count: number): number {
  if (count > LARGEST || count > reader.remaining) {
    throw refused("a length over what is left");
  }
  return count;
}

function mapOf(reader: Reader, count: number, depth: number): CborMap {
  const entries: [number | string, Cbor][] = [];
  for (let at = 0; at < count; at += 1) {
    const key = valueOf(reader, depth);
    if (typeof key !== "number" && typeof key !== "string") {
      throw refused("a key that is neither a number nor a text");
    }
    if (entries.some((entry) => entry[0] === key)) {
      throw refused("a key that is twice");
    }
    entries.push([key, valueOf(reader, depth)]);
  }
  return new CborMap(entries);
}

function arrayOf(reader: Reader, count: number, depth: number): Cbor[] {
  const items: Cbor[] = [];
  for (let at = 0; at < count; at += 1) {
    items.push(valueOf(reader, depth));
  }
  return items;
}

function simple(low: number): boolean | null {
  switch (low) {
    case 20:
      return false;
    case 21:
      return true;
    case 22:
      return null;
    default:
      throw refused("a value that no authenticator writes");
  }
}

function valueOf(reader: Reader, depth: number): Cbor {
  if (depth === DEEPEST) {
    throw refused("too many levels");
  }
  const first = reader.u8();
  const low = first & 31;
  const major = first >> 5;
  if (major === 7) {
    return simple(low);
  }
  const count = argument(reader, low);
  switch (major) {
    case 0:
      return count;
    case 1:
      return -1 - count;
    case 2:
      return reader.bytes(wholeOf(sized(reader, count)));
    case 3:
      return reader.text(wholeOf(sized(reader, count)));
    case 4:
      return arrayOf(reader, sized(reader, count), depth + 1);
    case 5:
      return mapOf(reader, sized(reader, count), depth + 1);
    default:
      throw refused("a tag");
  }
}

/** The next value of `reader`. It throws for a message that is cut or that no authenticator writes. */
export function readCbor(reader: Reader): Cbor {
  return valueOf(reader, 0);
}
