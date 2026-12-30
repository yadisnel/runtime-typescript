// The forms of MessagePack: each value takes the shortest one that holds it whole.

import { Bytes } from "../bytes/bytes.ts";
import { Writer } from "../bytes/writer.ts";
import {
  f32 as toF32,
  i32 as toI32,
  i64 as toI64,
  u32 as toU32,
  u64 as toU64,
  u8 as toU8,
} from "../num/convert.ts";
import { unfit } from "./errors.ts";
import {
  BIGINT,
  BOOLEAN,
  END,
  INTEGER,
  KEY,
  LIST,
  MAP,
  NOTHING,
  NUMBER,
  OBJECT,
  OTHER,
  SINGLE,
  TEXT,
  UNSIGNED,
} from "./parts.ts";

/** The classes whose objects have a form of their own. */
export interface Classes {
  bytes: Bytes;
  date: Date;
  view: Uint8Array;
}

/** How many lists and maps may be inside each other, as in a validation. */
export const MOST_LEVELS = 64;
const MILLISECONDS = 1000;
const NANOSECONDS = 1_000_000;
const WORD = 0x1_0000_0000;
/** The end of the seconds that the form of eight bytes holds. */
const LONG_SECONDS = 0x4_0000_0000;
const LEAST_I64 = -0x8000_0000_0000_0000n;
const GREATEST_I64 = 0x7fff_ffff_ffff_ffffn;
const GREATEST_U64 = 0xffff_ffff_ffff_ffffn;

/** The codes of a length: in the code itself up to `most`, and in 8, 16 or 32 bits. */
interface Lengths {
  short: number;
  most: number;
  codes: readonly [number | null, number, number];
}

const TEXTS: Lengths = { short: 0xa0, most: 31, codes: [0xd9, 0xda, 0xdb] };
const DATA: Lengths = { short: 0, most: -1, codes: [0xc4, 0xc5, 0xc6] };
const LISTS: Lengths = { short: 0x90, most: 15, codes: [null, 0xdc, 0xdd] };
const MAPS: Lengths = { short: 0x80, most: 15, codes: [null, 0xde, 0xdf] };

/** `value`, with one `NaN` for all of them: their bits depend on how they were made. */
export function oneNaN(value: number): number {
  return Number.isNaN(value) ? NaN : value;
}

function noForm(): TypeError {
  return unfit(
    "MessagePack has no form for a function, a symbol nor a promise",
    "ERR_MSGPACK_VALUE",
  );
}

/** Writes the parts of a value. */
export class Packer {
  readonly #out = new Writer(64);
  #level = 0;

  finish(): Bytes {
    return this.#out.finish();
  }

  /** Writes a part, of the kinds of `parts.ts`. */
  part(kind: i32, count: i64, held: unknown): void {
    switch (kind) {
      case NOTHING:
        return this.#code(0xc0);
      case BOOLEAN:
        return this.#code(count === 0 ? 0xc2 : 0xc3);
      case INTEGER:
        return this.#integer(count);
      case UNSIGNED:
        return this.#unsigned(toU64.wrapping(count));
      case LIST:
        return this.#open(LISTS, count);
      case MAP:
        return this.#open(MAPS, count);
      case END:
        this.#level -= 1;
        return undefined;
      case OTHER:
        throw noForm();
      default:
        return this.#held(kind, held);
    }
  }

  #held(kind: i32, held: unknown): void {
    if ((kind === TEXT || kind === KEY) && typeof held === "string") {
      return this.#text(held);
    }
    if (kind === NUMBER && typeof held === "number") {
      return this.#number(held);
    }
    if (kind === SINGLE && typeof held === "number") {
      this.#code(0xca);
      return this.#out.f32be(toF32(oneNaN(held)));
    }
    if (kind === BIGINT && typeof held === "bigint") {
      return this.#bigint(held);
    }
    if (kind === OBJECT && held instanceof Date) {
      return this.#instant(held.getTime());
    }
    if (kind === OBJECT && (held instanceof Bytes || held instanceof Uint8Array)) {
      this.#length(DATA, toI64(held.length));
      return this.#out.bytes(held);
    }
    throw noForm();
  }

  #code(code: number): void {
    this.#out.u8(toU8(code));
  }

  #text(text: string): void {
    const bytes = Bytes.from(text);
    this.#length(TEXTS, bytes.length);
    this.#out.bytes(bytes);
  }

  #open(form: Lengths, count: i64): void {
    this.#level += 1;
    if (this.#level > MOST_LEVELS) {
      throw unfit(
        `There are more than ${MOST_LEVELS} lists and objects inside each other`,
        "ERR_MSGPACK_VALUE",
      );
    }
    this.#length(form, count);
  }

  #length({ short, most, codes: [byte, half, word] }: Lengths, length: i64): void {
    const count = Number(length);
    if (count <= most) {
      this.#code(short + count);
    } else if (byte !== null && count <= 0xff) {
      this.#code(byte);
      this.#code(count);
    } else if (count <= 0xffff) {
      this.#code(half);
      this.#out.u16be(toU32(count));
    } else if (count < WORD) {
      this.#code(word);
      this.#out.u32be(toU32(count));
    } else {
      throw unfit(
        "A text, a list or an object has more than 4294967295 parts",
        "ERR_MSGPACK_VALUE",
      );
    }
  }

  #number(value: number): void {
    if (Number.isSafeInteger(value) && !Object.is(value, -0)) {
      return this.#integer(toI64(value));
    }
    this.#code(0xcb);
    return this.#out.f64be(oneNaN(value));
  }

  #bigint(value: bigint): void {
    if (value >= LEAST_I64 && value <= GREATEST_I64) {
      return this.#integer(toI64(value));
    }
    if (value < 0n || value > GREATEST_U64) {
      throw unfit("MessagePack has integers of up to 64 bits", "ERR_MSGPACK_VALUE");
    }
    return this.#unsigned(toU64(value));
  }

  #integer(value: i64): void {
    if (value >= 0) {
      return this.#unsigned(toU64(value));
    }
    if (value >= -32) {
      return this.#out.i8(toI32(value));
    }
    if (value >= -0x80) {
      this.#code(0xd0);
      return this.#out.i8(toI32(value));
    }
    if (value >= -0x8000) {
      this.#code(0xd1);
      return this.#out.i16be(toI32(value));
    }
    if (value >= -0x8000_0000) {
      this.#code(0xd2);
      return this.#out.i32be(toI32(value));
    }
    this.#code(0xd3);
    return this.#out.i64be(value);
  }

  #unsigned(value: u64): void {
    if (value <= 0x7f) {
      return this.#code(Number(value));
    }
    if (value <= 0xff) {
      this.#code(0xcc);
      return this.#code(Number(value));
    }
    if (value <= 0xffff) {
      this.#code(0xcd);
      return this.#out.u16be(toU32(value));
    }
    if (value <= 0xffff_ffff) {
      this.#code(0xce);
      return this.#out.u32be(toU32(value));
    }
    this.#code(0xcf);
    return this.#out.u64be(value);
  }

  /** An instant, by its milliseconds since 1970: the extension -1. */
  #instant(time: number): void {
    if (Number.isNaN(time)) {
      throw unfit("A date that is no instant has no form", "ERR_MSGPACK_VALUE");
    }
    const seconds = Math.floor(time / MILLISECONDS);
    const nanoseconds = (time - seconds * MILLISECONDS) * NANOSECONDS;
    if (seconds < 0 || seconds >= LONG_SECONDS) {
      this.#code(0xc7);
      this.#code(12);
      this.#code(0xff);
      this.#out.u32be(toU32(nanoseconds));
      return this.#out.i64be(toI64(seconds));
    }
    if (nanoseconds === 0 && seconds < WORD) {
      this.#code(0xd6);
      this.#code(0xff);
      return this.#out.u32be(toU32(seconds));
    }
    this.#code(0xd7);
    this.#code(0xff);
    this.#out.u32be(toU32(nanoseconds * 4 + Math.floor(seconds / WORD)));
    return this.#out.u32be(toU32(seconds % WORD));
  }
}
