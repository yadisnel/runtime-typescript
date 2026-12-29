// The values of the queries and of their rows as `crates/rt-std-sql/src/packed.rs` has them: a byte that says what a value
// is, and its contents.

import { Bytes } from "../bytes/bytes.ts";
import { Reader } from "../bytes/reader.ts";
import { Writer } from "../bytes/writer.ts";
import { f64, i32, i64, u32 } from "../num/convert.ts";
import { decimal } from "../num/decimal.ts";
import { floorDiv, floorMod, SECONDS_PER_DAY } from "../time/calendar.ts";
import {
  dateOf,
  epochDays,
  PlainDate,
  PlainDateTime,
  PlainTime,
  secondOf,
  timeAt,
} from "../time/plain.ts";
import { nanosOf, Timestamp, timestampOf } from "../time/timestamp.ts";
import { SqlError } from "./errors.ts";
import { rowFields, rowOf } from "./native.ts";
import { ListValue, type Parameter, type SqlScalar } from "./parameter.ts";

const NULL: u8 = 0;
const BOOL: u8 = 1;
const INT: u8 = 2;
const FLOAT: u8 = 3;
const DECIMAL: u8 = 4;
const TEXT: u8 = 5;
const BYTES: u8 = 6;
const TIMESTAMP: u8 = 7;
const DATE_TIME: u8 = 8;
const DATE: u8 = 9;
const TIME: u8 = 10;
const JSON_TEXT: u8 = 11;
const ARRAY: u8 = 12;

const MICROS_PER_SECOND: i64 = 1_000_000;
const NANOS_PER_MICRO: i64 = 1000;
const MICROS_PER_MILLI: i64 = 1000;
/** The first number that no `i64` is. */
const PAST_LONG = 9_223_372_036_854_775_808;

/** The classes of a column, by the names of `contracts/type-mapping.md`. */
interface Classes {
  decimal: decimal;
  bytes: Bytes;
  uint8Array: Uint8Array;
  timestamp: Timestamp;
  date: Date;
  plainDate: PlainDate;
  plainTime: PlainTime;
  plainDateTime: PlainDateTime;
}

/** The value of a field, or the place of its list. */
type Cell = null | boolean | i32 | i64 | f64 | string | bigint | object;

/** The type of a field, as `rowFields` writes it. */
interface Kind {
  readonly name: string;
  /** Of the elements of a list. */
  readonly element: Kind | null;
}

/** The fields of a row type, ready to read its rows. */
interface Fields {
  readonly text: string;
  readonly kinds: readonly { readonly column: string; readonly kind: Kind }[];
}

function decodeError(column: string): SqlError {
  const message = `the value of the column "${column}" is not of the type of its field`;
  return new SqlError(message, "ERR_SQL_DECODE");
}

function putBytes(out: Writer, tag: u8, bytes: Bytes | Uint8Array): void {
  out.u8(tag);
  out.u32le(u32(bytes.length));
  out.bytes(bytes);
}

function putText(out: Writer, tag: u8, text: string): void {
  putBytes(out, tag, Bytes.from(text));
}

function putLong(out: Writer, tag: u8, value: i64): void {
  out.u8(tag);
  out.i64le(value);
}

/** A number without a fraction goes as an integer, which every column of numbers takes. */
function putNumber(out: Writer, value: number | i32 | i64): void {
  const isWhole = Number.isInteger(value) && value >= -PAST_LONG && value < PAST_LONG;
  if (isWhole && !Object.is(value, -0)) {
    putLong(out, INT, i64(value));
    return;
  }
  out.u8(FLOAT);
  out.f64le(f64(value));
}

function microsOf(second: i64, nanos: i64): i64 {
  return second * MICROS_PER_SECOND + floorDiv(nanos, NANOS_PER_MICRO);
}

function putDate(out: Writer, value: Date): void {
  const time = value.getTime();
  if (Number.isNaN(time)) {
    throw new SqlError("an invalid date is not a value of a database", "ERR_SQL_PARAMETER");
  }
  putLong(out, TIMESTAMP, i64(time) * MICROS_PER_MILLI);
}

function putObject(
  out: Writer,
  value: Exclude<SqlScalar, null | undefined | boolean | number | i32 | i64 | string | bigint>,
): void {
  if (value instanceof Timestamp) {
    putLong(out, TIMESTAMP, microsOf(value.epochSeconds, nanosOf(value)));
  } else if (value instanceof Date) {
    putDate(out, value);
  } else if (value instanceof PlainDate) {
    putLong(out, DATE, epochDays(value));
  } else if (value instanceof PlainTime) {
    putLong(out, TIME, microsOf(secondOf(value), value.nanosecond));
  } else if (value instanceof PlainDateTime) {
    const second = epochDays(value.date) * SECONDS_PER_DAY + secondOf(value.time);
    putLong(out, DATE_TIME, microsOf(second, value.time.nanosecond));
  } else if (value instanceof decimal) {
    putText(out, DECIMAL, value.toString());
  } else {
    putBytes(out, BYTES, value);
  }
}

function put(out: Writer, value: Parameter): void {
  if (value === null || value === undefined) {
    out.u8(NULL);
  } else if (typeof value === "string") {
    putText(out, TEXT, value);
  } else if (typeof value === "number") {
    putNumber(out, value);
  } else if (typeof value === "boolean") {
    out.u8(BOOL);
    out.u8(value ? 1 : 0);
  } else if (typeof value === "bigint") {
    putText(out, DECIMAL, value.toString());
  } else if (value instanceof ListValue) {
    out.u8(ARRAY);
    out.u32le(u32(value.items.length));
    for (const item of value.items) {
      put(out, item);
    }
  } else {
    putObject(out, value);
  }
}

export function packed(values: readonly Parameter[]): Bytes {
  const out = new Writer();
  for (const value of values) {
    put(out, value);
  }
  return out.finish();
}

function kindOf(text: string): Kind {
  const present = text.startsWith("?") ? text.slice(1) : text;
  return present.startsWith("[]")
    ? { name: "[]", element: kindOf(present.slice(2)) }
    : { name: present, element: null };
}

/** The fields of the type `Row`. A row without a type has none. */
export function fieldsOf<Row>(): Fields {
  const text = rowFields<Row, Classes>();
  const lines = text === "" ? [] : text.split("\n");
  const kinds = lines.map((line) => {
    const space = line.indexOf(" ");
    return { column: line.slice(space + 1), kind: kindOf(line.slice(0, space)) };
  });
  return { text, kinds };
}

function momentOf(micros: i64): Timestamp {
  const second = floorDiv(micros, MICROS_PER_SECOND);
  return timestampOf(second, floorMod(micros, MICROS_PER_SECOND) * NANOS_PER_MICRO);
}

function clockOf(micros: i64): PlainTime {
  const second = floorDiv(micros, MICROS_PER_SECOND);
  return timeAt(second, floorMod(micros, MICROS_PER_SECOND) * NANOS_PER_MICRO);
}

function dateTimeOf(micros: i64): PlainDateTime {
  const perDay = SECONDS_PER_DAY * MICROS_PER_SECOND;
  return new PlainDateTime(dateOf(floorDiv(micros, perDay)), clockOf(floorMod(micros, perDay)));
}

function jsonCell(text: string): Cell {
  const value: unknown = JSON.parse(text);
  if (
    typeof value === "string" ||
    typeof value === "number" ||
    typeof value === "boolean" ||
    typeof value === "object"
  ) {
    return value;
  }
  return null;
}

/** The value of a text, whose field may be of a type that the bytes have no tag for. */
function textCell(tag: u8, name: string, text: string): Cell {
  if (tag === JSON_TEXT) {
    return jsonCell(text);
  }
  if (tag === DECIMAL) {
    return name === "bigint" ? BigInt(text) : decimal.parse(text);
  }
  return text;
}

function longCell(tag: u8, name: string, value: i64): Cell {
  switch (tag) {
    case INT:
      return name === "i32" ? i32(value) : value;
    case TIMESTAMP:
      return name === "date"
        ? new Date(Number(floorDiv(value, MICROS_PER_MILLI)))
        : momentOf(value);
    case DATE_TIME:
      return dateTimeOf(value);
    case DATE:
      return dateOf(value);
    default:
      return clockOf(value);
  }
}

/** The rows that came together. */
export class Rows<Row> {
  readonly #fields: Fields;
  readonly #from: Reader;
  #lists: Cell[][] = [];

  constructor(fields: Fields, bytes: Bytes) {
    this.#fields = fields;
    this.#from = new Reader(bytes);
  }

  /** The next row; the caller knows how many there are. */
  next(): Row {
    this.#lists = [];
    let current = "";
    const refuse = (column: string): void => {
      throw decodeError(column);
    };
    try {
      const cells: Cell[] = [];
      for (const { column, kind } of this.#fields.kinds) {
        current = column;
        cells.push(this.#cell(kind));
      }
      return rowOf<Row, Classes, Cell>(cells, this.#lists, refuse);
    } catch (error) {
      // A text that is no JSON, or a date that `rt:time` does not have.
      throw error instanceof SqlError ? error : decodeError(current);
    }
  }

  #cell(kind: Kind): Cell {
    const from = this.#from;
    const tag = from.u8();
    switch (tag) {
      case NULL:
        return null;
      case BOOL:
        return from.u8() !== 0;
      case FLOAT:
        return from.f64le();
      case BYTES: {
        const bytes = from.bytes(from.u32le());
        return kind.name === "uint8Array" ? bytes.toUint8Array() : bytes;
      }
      case DECIMAL:
      case TEXT:
      case JSON_TEXT:
        return textCell(tag, kind.name, from.text(from.u32le()));
      case ARRAY:
        return this.#list(kind.element ?? kind);
      default:
        return longCell(tag, kind.name, from.i64le());
    }
  }

  #list(element: Kind): i32 {
    const count = this.#from.u32le();
    const cells: Cell[] = [];
    for (let at: u32 = 0; at < count; at += 1) {
      cells.push(this.#cell(element));
    }
    this.#lists.push(cells);
    return i32(this.#lists.length - 1);
  }
}
