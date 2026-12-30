// The values that go with the text of a query (036), which never become a part of it.

import { Bytes } from "../bytes/bytes.ts";
import { decimal } from "../num/decimal.ts";
import { PlainDate, PlainDateTime, PlainTime } from "../time/plain.ts";
import { Timestamp } from "../time/timestamp.ts";
import { SqlError } from "./errors.ts";

/** A value that a database keeps. */
export type SqlScalar =
  | null
  | undefined
  | boolean
  | number
  | i32
  | i64
  | string
  | bigint
  | decimal
  | Bytes
  | Uint8Array
  | Date
  | Timestamp
  | PlainDate
  | PlainTime
  | PlainDateTime;

/** A list that is one parameter. */
export class ListValue {
  readonly items: readonly Parameter[];

  constructor(items: readonly Parameter[]) {
    this.items = items;
  }
}

export type Parameter = SqlScalar | ListValue;

function isObjectOfColumn(value: unknown): value is Exclude<SqlScalar, null | undefined> {
  return value instanceof Date ||
    value instanceof Bytes ||
    value instanceof Uint8Array ||
    value instanceof Timestamp ||
    value instanceof decimal ||
    value instanceof PlainDate ||
    value instanceof PlainTime ||
    value instanceof PlainDateTime;
}

/** The parameter of a value whose type nobody checked, as that of a property of a row. */
export function parameterOf(value: unknown, name: string): Parameter {
  const held = value;
  if (typeof value === "number") {
    // An integer of 64 bits may have digits that a `number` does not.
    return value === held ? value : BigInt(String(held));
  }
  if (
    value === null ||
    value === undefined ||
    typeof value === "string" ||
    typeof value === "boolean" ||
    typeof value === "bigint"
  ) {
    return value;
  }
  if (isObjectOfColumn(value)) {
    return value;
  }
  if (Array.isArray(value)) {
    const items: unknown[] = value;
    return new ListValue(items.map((item) => parameterOf(item, name)));
  }
  throw new SqlError(`the column "${name}" has no value for a database`, "ERR_SQL_PARAMETER");
}
