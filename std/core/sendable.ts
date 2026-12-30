import type { Bytes } from "../bytes/mod.ts";
import type { HashMap, Vec } from "../collections/mod.ts";
import type { decimal } from "../num/mod.ts";

/**
 * A value that can be copied to another core. The compiler looks at what an object has: a function, a promise, a symbol
 * or something that belongs to one core, such as a lock or a socket, is `core::not-sendable`.
 */
export type Sendable =
  | string
  | number
  | i32
  | i64
  | u8
  | u32
  | u64
  | f32
  | bigint
  | boolean
  | null
  | undefined
  | void
  | Bytes
  | readonly Sendable[]
  | object
  | Map<Sendable, Sendable>
  | Set<Sendable>
  | Vec<Sendable>
  | HashMap<Sendable, Sendable>
  | Date
  | decimal;
