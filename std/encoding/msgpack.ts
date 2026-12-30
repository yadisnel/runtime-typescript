// MessagePack (027 FR-004), as its specification of version 2.0 says, with the extension for instants.

import { Bytes } from "../bytes/bytes.ts";
import { validate } from "../web/validated.ts";
import { malformed } from "./errors.ts";
import { Tree } from "./msgpack_tree.ts";
import { type Classes, Packer } from "./msgpack_writer.ts";
import { packed } from "./native.ts";

/**
 * The bytes of `value`. A property that holds `undefined` is left out.
 * @example
 * ```ts
 * const bytes = msgpack.encode({ id: 1, name: "Ada" });
 * console.log(msgpack.decode<{ id: number; name: string }>(bytes).name); // Ada
 * ```
 */
export function encode<T>(value: T): Bytes {
  const packer = new Packer();
  packed<T, Classes>(value, (kind, count, held) => packer.part(kind, count, held));
  return packer.finish();
}

/**
 * The `T` that some bytes are, checked against the type.
 * @example
 * ```ts
 * const bytes = msgpack.encode([1, 2, 3]);
 * console.log(msgpack.decode<number[]>(bytes).length); // 3
 * ```
 */
export function decode<T>(data: Bytes | Uint8Array): T {
  const tree = new Tree(data instanceof Bytes ? data : Bytes.view(data));
  const value = tree.value();
  if (!tree.isDone()) {
    throw malformed(
      `There are more bytes after the value, at position ${tree.position}`,
      "ERR_MSGPACK",
    );
  }
  return validate<T>(value);
}
