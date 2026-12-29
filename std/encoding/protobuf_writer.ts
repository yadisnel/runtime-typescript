// The bytes of a message of Protocol Buffers: its fields by their numbers, and then those that the schema did not know.

import { Bytes } from "../bytes/bytes.ts";
import { Writer } from "../bytes/writer.ts";
import {
  f32 as toF32,
  i32 as toI32,
  i64 as toI64,
  u32 as toU32,
  u64 as toU64,
} from "../num/convert.ts";
import { unfit } from "./errors.ts";
import { MOST_LEVELS, oneNaN } from "./msgpack_writer.ts";
import {
  BIGINT,
  BOOLEAN,
  INTEGER,
  LIST,
  MAP,
  NOTHING,
  NUMBER,
  OBJECT,
  SINGLE,
  TEXT,
  UNSIGNED,
} from "./parts.ts";
import type { Part } from "./protobuf_parts.ts";
import {
  type Field,
  type Kind,
  LENGTH,
  type Message,
  messageAt,
  type Schema,
} from "./protobuf_schema.ts";

/** The least and the greatest integer of a type. */
function rangeOf(name: string): [bigint, bigint] {
  const isUnsigned = name.startsWith("u") || name.startsWith("f");
  if (name.endsWith("32")) {
    return isUnsigned ? [0n, 0xffff_ffffn] : [-0x8000_0000n, 0x7fff_ffffn];
  }
  return isUnsigned
    ? [0n, 0xffff_ffff_ffff_ffffn]
    : [-0x8000_0000_0000_0000n, 0x7fff_ffff_ffff_ffffn];
}

/** The unknown fields of the messages that were read, by their objects. */
export type Kept = WeakMap<object, Bytes>;

/** Writes the messages of a schema. */
export class MessageWriter {
  readonly #schema: Schema;
  readonly #kept: Kept;
  #level = 0;

  constructor(schema: Schema, kept: Kept) {
    this.#schema = schema;
    this.#kept = kept;
  }

  message({ fields, byName }: Message, value: Part): Bytes {
    if (value.kind !== MAP) {
      throw unfit("A message is an object", "ERR_PROTOBUF_VALUE");
    }
    this.#level += 1;
    if (this.#level > MOST_LEVELS) {
      throw unfit(
        `There are more than ${MOST_LEVELS} messages inside each other`,
        "ERR_PROTOBUF_VALUE",
      );
    }
    const other = value.keys.find((key) => !byName.has(key));
    if (other !== undefined) {
      throw unfit(`The message has no field "${other}"`, "ERR_PROTOBUF_VALUE");
    }
    const out = new Writer();
    const used = new Map<string, string>();
    for (const field of fields) {
      const part = value.under(field.name);
      if (part === undefined || part.kind === NOTHING) {
        continue;
      }
      if (field.label.startsWith("of")) {
        const first = used.get(field.label);
        if (first !== undefined) {
          throw unfit(
            `The fields "${first}" and "${field.name}" are of one oneof`,
            "ERR_PROTOBUF_VALUE",
          );
        }
        used.set(field.label, field.name);
      }
      this.#field(out, field, part);
    }
    const { held } = value;
    const kept = typeof held === "object" && held !== null ? this.#kept.get(held) : undefined;
    if (kept !== undefined) {
      out.bytes(kept);
    }
    this.#level -= 1;
    return out.finish();
  }

  #field(out: Writer, field: Field, part: Part): void {
    const { number, name, label, kind, key } = field;
    if (key !== null) {
      this.#entries(out, field, key, part);
    } else if (label === "packed") {
      const together = new Writer();
      for (const element of listOf(field, part)) {
        this.#value(together, kind, element, name);
      }
      if (together.length > 0) {
        tag(out, number, LENGTH);
        block(out, together.finish());
      }
    } else if (label === "list") {
      for (const element of listOf(field, part)) {
        tag(out, number, kind.wire);
        this.#value(out, kind, element, name);
      }
    } else {
      const value = new Writer();
      this.#value(value, kind, part, name);
      const bytes = value.finish();
      if (label !== "one" || kind.name === "message" || !isDefault(kind, bytes)) {
        tag(out, number, kind.wire);
        out.bytes(bytes);
      }
    }
  }

  /** The entries of a map: messages with the key in the field 1 and the value in the field 2. */
  #entries(out: Writer, field: Field, key: Kind, part: Part): void {
    for (const { inside: [first, second] } of listOf(field, part)) {
      if (first === undefined || second === undefined) {
        throw unfit(`An entry of "${field.name}" is a key and a value`, "ERR_PROTOBUF_VALUE");
      }
      const entry = new Writer();
      tag(entry, 1, key.wire);
      this.#value(entry, key, first, field.name);
      tag(entry, 2, field.kind.wire);
      this.#value(entry, field.kind, second, field.name);
      tag(out, field.number, LENGTH);
      block(out, entry.finish());
    }
  }

  /** Writes a value without its tag, with its length before it when it needs one. */
  #value(out: Writer, kind: Kind, part: Part, name: string): void {
    const { held } = part;
    switch (kind.name) {
      case "message":
        return block(out, this.message(messageAt(this.#schema, kind.message), part));
      case "string":
        if (part.kind === TEXT && typeof held === "string") {
          return block(out, Bytes.from(held));
        }
        break;
      case "bytes":
        if (part.kind === OBJECT && (held instanceof Bytes || held instanceof Uint8Array)) {
          out.varU64(toU64(held.length));
          return out.bytes(held);
        }
        break;
      case "bool":
        if (part.kind === BOOLEAN) {
          return out.varU64(toU64(part.count));
        }
        break;
      case "double":
      case "float":
        if ((part.kind === NUMBER || part.kind === SINGLE) && typeof held === "number") {
          return kind.name === "float" ? out.f32le(toF32(oneNaN(held))) : out.f64le(oneNaN(held));
        }
        break;
      default:
        return integer(out, kind.name, wholeOf(part, kind.name, name));
    }
    throw unfit(`The value of "${name}" is no ${kind.name}`, "ERR_PROTOBUF_VALUE");
  }
}

function tag(out: Writer, number: number, wire: number): void {
  out.varU64(toU64(number * 8 + wire));
}

function block(out: Writer, bytes: Bytes): void {
  out.varU64(toU64(bytes.length));
  out.bytes(bytes);
}

/** Whether the bytes of a value are those of the one that its type has by default. */
function isDefault(kind: Kind, bytes: Bytes): boolean {
  return kind.wire === LENGTH
    ? bytes.length === 1
    : bytes.asUint8Array().every((byte) => byte === 0);
}

function listOf({ name }: Field, part: Part): readonly Part[] {
  if (part.kind !== LIST) {
    throw unfit(`The value of "${name}" is no list`, "ERR_PROTOBUF_VALUE");
  }
  return part.inside;
}

/** The integer of a part, in the range of its type. */
function wholeOf({ kind, count, held }: Part, type: string, name: string): bigint {
  let whole: bigint | undefined;
  if (kind === INTEGER) {
    whole = BigInt(`${count}`);
  } else if (kind === UNSIGNED) {
    whole = BigInt(`${toU64.wrapping(count)}`);
  } else if (kind === BIGINT && typeof held === "bigint") {
    whole = held;
  } else if (kind === NUMBER && typeof held === "number" && Number.isInteger(held)) {
    whole = BigInt(held);
  }
  const [least, greatest] = rangeOf(type);
  if (whole === undefined || whole < least || whole > greatest) {
    throw unfit(`The value of "${name}" is no ${type}`, "ERR_PROTOBUF_VALUE");
  }
  return whole;
}

function integer(out: Writer, type: string, value: bigint): void {
  switch (type) {
    case "sint32":
    case "sint64":
      return out.varI64(toI64(value));
    case "fixed32":
      return out.u32le(toU32(value));
    case "sfixed32":
      return out.i32le(toI32(value));
    case "fixed64":
      return out.u64le(toU64(value));
    case "sfixed64":
      return out.i64le(toI64(value));
    default:
      // A negative integer has the 64 bits of its two's complement.
      return out.varU64(toU64.wrapping(value));
  }
}
