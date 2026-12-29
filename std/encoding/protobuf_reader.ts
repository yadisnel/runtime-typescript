// The values of a message of Protocol Buffers, before they are checked against a type, and the bytes of its unknown fields.

import { Bytes } from "../bytes/bytes.ts";
import { Reader } from "../bytes/reader.ts";
import { Writer } from "../bytes/writer.ts";
import { i32 as toI32, i64 as toI64, u32 as toU32, u64 as toU64 } from "../num/convert.ts";
import { malformed } from "./errors.ts";
import { MOST_LEVELS } from "./msgpack_writer.ts";
import {
  type Field,
  FIXED32,
  FIXED64,
  type Kind,
  LENGTH,
  type Message,
  messageAt,
  type Schema,
  VARINT,
} from "./protobuf_schema.ts";

const START_GROUP = 3;
const END_GROUP = 4;
const GREATEST_NUMBER = 536_870_911;
/** The most bytes of a varint. */
const LONGEST = 10;
const GREATEST_SAFE = 9_007_199_254_740_991;

/** The values that a message has so far. */
export class Found {
  readonly values = new Map<string, unknown>();
  /** The entries of each map. */
  readonly maps = new Map<string, Map<unknown, unknown>>();
  /** The bytes of the unknown fields, each with its tag. */
  readonly kept = new Writer();

  constructor(readonly message: Message) {}
}

function malformedAt(message: string, position: i64): SyntaxError {
  return malformed(`${message}, at position ${position}`, "ERR_PROTOBUF");
}

function integerOf(value: i64 | u64): number | bigint {
  const near = Number(value);
  return Math.abs(near) <= GREATEST_SAFE ? near : BigInt(`${value}`);
}

/** Reads the messages of a schema. */
export class MessageReader {
  readonly #schema: Schema;
  readonly #data: Bytes;
  readonly #from: Reader;
  #level = 0;

  constructor(schema: Schema, data: Bytes) {
    this.#schema = schema;
    this.#data = data;
    this.#from = new Reader(data);
  }

  whole(): Found {
    const found = new Found(this.#schema.root);
    this.#fields(found, this.#data.length);
    return found;
  }

  /** Reads the fields up to `end` over those that `found` has. */
  #fields(found: Found, end: i64): void {
    this.#level += 1;
    if (this.#level > MOST_LEVELS) {
      throw malformedAt(
        `There are more than ${MOST_LEVELS} messages inside each other`,
        this.#from.position,
      );
    }
    while (this.#from.position < end) {
      const start = this.#from.position;
      const [number, wire] = this.#tag(end);
      const field = found.message.byNumber.get(number);
      if (field === undefined || !this.#read(found, field, wire, end)) {
        this.#skip(number, wire, end, 0);
        found.kept.bytes(this.#data.slice(start, this.#from.position));
      }
    }
    this.#level -= 1;
  }

  #tag(end: i64): [number, number] {
    const at = this.#from.position;
    const tag = Number(this.#varint(end));
    const number = Math.floor(tag / 8);
    if (number === 0 || number > GREATEST_NUMBER) {
      throw malformedAt("There is no field with this number", at);
    }
    return [number, tag % 8];
  }

  /** The 64 low bits of a varint. */
  #varint(end: i64): u64 {
    const at = this.#from.position;
    let value: u64 = 0;
    let shift: i32 = 0;
    for (let count = 0; count < LONGEST; count += 1) {
      this.#need(1, end);
      const byte = toU64(this.#from.u8());
      value |= (byte & 127) << shift;
      if (byte < 128) {
        return value;
      }
      shift += 7;
    }
    throw malformedAt("An integer has more than ten bytes", at);
  }

  /** Throws unless there are `count` bytes before `end`. */
  #need(count: i64, end: i64): void {
    if (count > end - this.#from.position) {
      throw malformedAt("The bytes end inside a value", this.#from.position);
    }
  }

  /** Where the value after its length ends. */
  #block(end: i64): i64 {
    const at = this.#from.position;
    const length = this.#varint(end);
    if (length > toU64(end - this.#from.position)) {
      throw malformedAt("A value is longer than the bytes left", at);
    }
    return this.#from.position + toI64(length);
  }

  /** Goes past the value of an unknown field. */
  #skip(number: number, wire: number, end: i64, level: number): void {
    switch (wire) {
      case VARINT:
        this.#varint(end);
        return;
      case FIXED64:
        this.#need(8, end);
        return this.#from.skip(8);
      case FIXED32:
        this.#need(4, end);
        return this.#from.skip(4);
      case LENGTH:
        this.#from.position = this.#block(end);
        return;
      case START_GROUP:
        return this.#group(number, end, level + 1);
      default:
        throw malformedAt("A field has no type that Protocol Buffers knows", this.#from.position);
    }
  }

  /** Goes past the fields of a group, which other versions of the language have. */
  #group(group: number, end: i64, level: number): void {
    if (level > MOST_LEVELS) {
      throw malformedAt(
        `There are more than ${MOST_LEVELS} groups inside each other`,
        this.#from.position,
      );
    }
    for (;;) {
      const at = this.#from.position;
      const [number, wire] = this.#tag(end);
      if (wire !== END_GROUP) {
        this.#skip(number, wire, end, level);
      } else if (number === group) {
        return;
      } else {
        throw malformedAt("A group ends with the number of another", at);
      }
    }
  }

  /** Reads the value of a field, or says that its bytes are of another type. */
  #read(found: Found, field: Field, wire: number, end: i64): boolean {
    const { name, label, kind, key } = field;
    if (key !== null) {
      return wire === LENGTH && this.#entry(found, field, key, this.#block(end));
    }
    if (label === "list" || label === "packed") {
      return this.#elements(found, field, wire, end);
    }
    if (wire !== kind.wire) {
      return false;
    }
    if (label.startsWith("of")) {
      for (const other of found.message.fields) {
        if (other.label === label && other !== field) {
          found.values.delete(other.name);
        }
      }
    }
    const before = found.values.get(name);
    found.values.set(name, this.#value(kind, end, before instanceof Found ? before : null));
    return true;
  }

  /** Reads an element of a list, or several that go together, whatever the schema says of them. */
  #elements(found: Found, { name, kind }: Field, wire: number, end: i64): boolean {
    const isTogether = wire === LENGTH && kind.wire !== LENGTH;
    if (!isTogether && wire !== kind.wire) {
      return false;
    }
    const known = found.values.get(name);
    const list: unknown[] = Array.isArray(known) ? known : [];
    if (isTogether) {
      const last = this.#block(end);
      while (this.#from.position < last) {
        list.push(this.#value(kind, last, null));
      }
    } else {
      list.push(this.#value(kind, end, null));
    }
    found.values.set(name, list);
    return true;
  }

  /** Reads an entry of a map, whose last value of a key is the one that stays. */
  #entry(found: Found, { name, kind }: Field, key: Kind, end: i64): boolean {
    let first = this.#usual(key);
    let second = this.#usual(kind);
    while (this.#from.position < end) {
      const [number, wire] = this.#tag(end);
      if (number === 1 && wire === key.wire) {
        first = this.#value(key, end, null);
      } else if (number === 2 && wire === kind.wire) {
        second = this.#value(kind, end, second instanceof Found ? second : null);
      } else {
        this.#skip(number, wire, end, 0);
      }
    }
    const entries = found.maps.get(name) ?? new Map<unknown, unknown>();
    entries.set(first, second);
    found.maps.set(name, entries);
    return true;
  }

  /** The value of a type that no bytes gave. */
  #usual(kind: Kind): unknown {
    return kind.name === "message"
      ? new Found(messageAt(this.#schema, kind.message))
      : usualOf(kind);
  }

  /** Reads a value. A message goes over the one before it, if there is one. */
  #value(kind: Kind, end: i64, before: Found | null): unknown {
    switch (kind.wire) {
      case VARINT:
        return varintOf(kind.name, this.#varint(end));
      case FIXED64:
        this.#need(8, end);
        if (kind.name === "double") {
          return this.#from.f64le();
        }
        return integerOf(kind.name === "fixed64" ? this.#from.u64le() : this.#from.i64le());
      case FIXED32:
        this.#need(4, end);
        if (kind.name === "float") {
          return this.#from.f32le();
        }
        return kind.name === "fixed32" ? this.#from.u32le() : this.#from.i32le();
      default:
        return this.#long(kind, this.#block(end), before);
    }
  }

  #long(kind: Kind, end: i64, before: Found | null): unknown {
    if (kind.name === "message") {
      const found = before ?? new Found(messageAt(this.#schema, kind.message));
      this.#fields(found, end);
      return found;
    }
    const at = this.#from.position;
    const bytes = this.#from.bytes(end - at);
    if (kind.name === "bytes") {
      return bytes;
    }
    try {
      return bytes.toText(true);
    } catch {
      throw malformedAt("A text is not UTF-8", at);
    }
  }
}

/** The value that a field has when no bytes give it. */
export function usualOf(kind: Kind): unknown {
  switch (kind.name) {
    case "string":
      return "";
    case "bytes":
      return Bytes.empty();
    case "bool":
      return false;
    default:
      return 0;
  }
}

function varintOf(type: string, bits: u64): unknown {
  switch (type) {
    case "bool":
      return bits !== 0;
    case "int32":
      return toI32.wrapping(bits);
    case "uint32":
      return toU32.wrapping(bits);
    case "int64":
      return integerOf(toI64.wrapping(bits));
    case "uint64":
      return integerOf(bits);
    case "sint32": {
      const low = toU32.wrapping(bits);
      return toI32.wrapping(low >> 1) ^ -toI32.wrapping(low & 1);
    }
    default:
      return integerOf(toI64.wrapping(bits >> 1) ^ -toI64.wrapping(bits & 1));
  }
}
