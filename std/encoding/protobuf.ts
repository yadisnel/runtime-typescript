// Protocol Buffers (027 FR-005): the messages of a schema of proto3 as values of a type.

import { Bytes } from "../bytes/bytes.ts";
import { validate } from "../web/validated.ts";
import { type Classes } from "./msgpack_writer.ts";
import { packed } from "./native.ts";
import { objectOf } from "./objects.ts";
import { type Part, Parts } from "./protobuf_parts.ts";
import { Found, MessageReader, usualOf } from "./protobuf_reader.ts";
import { type Field, type Schema, schemaOf } from "./protobuf_schema.ts";
import { type Kept, MessageWriter } from "./protobuf_writer.ts";

/**
 * A message of a schema, whose values are of the type `M`.
 * @example
 * ```ts
 * interface Point { x: i32 }
 * const points = protobuf.schema<Point>(`syntax = "proto3"; message Point { int32 x = 1; }`);
 * console.log(points.read(points.write({ x: 5 })).x); // 5
 * ```
 */
export class ProtoSchema<M> {
  readonly #schema: Schema;
  readonly #checked: (value: unknown) => M;
  readonly #parts: (message: M) => Part;
  readonly #kept: Kept = new WeakMap();

  constructor(described: string, checked: (value: unknown) => M, parts: (message: M) => Part) {
    this.#schema = schemaOf(described);
    this.#checked = checked;
    this.#parts = parts;
  }

  /** The bytes of a message, for `encode`. */
  write(message: M): Bytes {
    return new MessageWriter(this.#schema, this.#kept).message(
      this.#schema.root,
      this.#parts(message),
    );
  }

  /** The message that some bytes are, for `decode`. */
  read(data: Bytes): M {
    const found = new MessageReader(this.#schema, data).whole();
    const message = this.#checked(plain(found));
    if (hasUnknown(found)) {
      keep(this.#kept, found, this.#parts(message));
    }
    return message;
  }
}

function isMessage({ kind }: Field): boolean {
  return kind.name === "message";
}

/** The messages inside another: those of a field, by their place. */
function insideOf(found: Found, field: Field): readonly Found[] {
  if (!isMessage(field)) {
    return [];
  }
  const value = field.key === null
    ? found.values.get(field.name)
    : [...found.maps.get(field.name)?.values() ?? []];
  const values: unknown[] = Array.isArray(value) ? value : [value];
  return values.filter((one) => one instanceof Found);
}

function hasUnknown(found: Found): boolean {
  return found.kept.length > 0 ||
    found.message.fields.some((field) => insideOf(found, field).some(hasUnknown));
}

/** Notes the unknown fields of each message by the object of the program that it is. */
function keep(kept: Kept, found: Found, part: Part): void {
  const { held } = part;
  if (found.kept.length > 0 && typeof held === "object" && held !== null) {
    kept.set(held, found.kept.finish());
  }
  for (const field of found.message.fields) {
    const value = part.under(field.name);
    insideOf(found, field).forEach((inner, at) => {
      const isAlone = field.key === null && field.label !== "list";
      const element = isAlone ? value : value?.inside[at];
      const object = field.key === null ? element : element?.inside[1];
      if (object !== undefined) {
        keep(kept, inner, object);
      }
    });
  }
}

function plainValue(value: unknown): unknown {
  return value instanceof Found ? plain(value) : value;
}

/** The value of a field, or that of its type by default; `undefined` when it has none. */
function plainField(found: Found, { name, label, kind, key }: Field): unknown {
  const value = found.values.get(name);
  if (key !== null) {
    const entries = [...found.maps.get(name) ?? new Map<unknown, unknown>()];
    return entries.map(([first, second]) => [first, plainValue(second)]);
  }
  if (label === "list" || label === "packed") {
    return Array.isArray(value) ? value.map(plainValue) : [];
  }
  const isUsual = value === undefined && label === "one" && kind.name !== "message";
  return isUsual ? usualOf(kind) : plainValue(value);
}

/** The object of a message, with the value of each field that no bytes gave when it always has one. */
function plain(found: Found): unknown {
  const keys: string[] = [];
  const values: unknown[] = [];
  for (const field of found.message.fields) {
    const value = plainField(found, field);
    if (value !== undefined) {
      keys.push(field.name);
      values.push(value);
    }
  }
  return objectOf(keys, values);
}

/**
 * The schema of a message of the text of a `.proto` file, which the compiler reads and gives here as its fields.
 * @example
 * ```ts
 * interface User { id: i32; name: string }
 * const users = protobuf.schema<User>(`
 *   syntax = "proto3";
 *   message User { int32 id = 1; string name = 2; }
 * `);
 * const bytes = protobuf.encode(users, { id: 1, name: "Ada" });
 * console.log(protobuf.decode(users, bytes).name); // Ada
 * ```
 */
export function schema<M>(protoSource: string): ProtoSchema<M> {
  return new ProtoSchema<M>(
    protoSource,
    (value) => validate<M>(value),
    (message) => {
      const parts = new Parts();
      packed<M, Classes>(message, (kind, count, held) => parts.tell(kind, count, held));
      return parts.value();
    },
  );
}

/**
 * The bytes of a message.
 * @example
 * ```ts
 * interface Point { x: i32 }
 * const points = protobuf.schema<Point>(`syntax = "proto3"; message Point { int32 x = 1; }`);
 * console.log(protobuf.encode(points, { x: 5 }).toHex()); // 0805
 * ```
 */
export function encode<M>(schema: ProtoSchema<M>, message: M): Bytes {
  return schema.write(message);
}

/**
 * The message that some bytes are.
 * @example
 * ```ts
 * interface Point { x: i32 }
 * const points = protobuf.schema<Point>(`syntax = "proto3"; message Point { int32 x = 1; }`);
 * console.log(protobuf.decode(points, new Uint8Array([8, 5])).x); // 5
 * ```
 */
export function decode<M>(schema: ProtoSchema<M>, data: Bytes | Uint8Array): M {
  return schema.read(data instanceof Bytes ? data : Bytes.view(data));
}
