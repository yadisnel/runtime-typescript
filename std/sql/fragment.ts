// The pieces of a query: the text of the program, and its values, which never become text.

import { SqlError } from "./errors.ts";
import { ListValue, type Parameter, parameterOf, type SqlScalar } from "./parameter.ts";

/** What a query takes as a parameter. */
export type SqlValue = SqlScalar | SqlValue[] | SqlFragment;

/** What makes a query. */
type Part = { readonly kind: "text"; readonly text: string } | {
  readonly kind: "value";
  readonly value: Parameter;
} | { readonly kind: "name"; readonly name: string } | { readonly kind: "nothing" };

export type Dialect = "postgres" | "mysql" | "sqlite";

/** A query as its database takes it. */
export interface Rendered {
  readonly text: string;
  readonly values: readonly Parameter[];
}

const NAME = /^[A-Za-z_][A-Za-z0-9_$]*$/;
const NOT_IN = /\bnot\s+in\s*$/i;
/** What the protocols have room for. */
const MOST_VALUES = 65_535;
/** SQLite has fewer. */
const MOST_OF_SQLITE = 32_766;

/**
 * A piece of a query, with its own parameters.
 * @example
 * ```ts
 * async function names(isNewestFirst: boolean): Promise<string[]> {
 *   const order: SqlFragment = isNewestFirst ? sql.fragment`order by id desc` : sql.fragment`order by id`;
 *   const rows = await sql<{ name: string }>`select name from users ${order}`;
 *   return rows.map((row) => row.name);
 * }
 * ```
 */
export class SqlFragment {
  readonly #parts: readonly Part[];

  private constructor(parts: readonly Part[]) {
    this.#parts = parts;
  }

  /** The piece of a template: its texts with the values between them. */
  static ofTemplate(strings: readonly string[], values: readonly SqlValue[]): SqlFragment {
    const parts: Part[] = [];
    for (const [at, written] of strings.entries()) {
      parts.push(text(written));
      if (at < values.length) {
        parts.push(...partsOf(values[at]));
      }
    }
    return new SqlFragment(parts);
  }

  static ofName(name: string): SqlFragment {
    if (!NAME.test(name)) {
      throw new SqlError(`${JSON.stringify(name)} is not a name`, "ERR_SQL_IDENTIFIER");
    }
    return new SqlFragment([{ kind: "name", name }]);
  }

  /** The values between brackets. An empty list has no value, and `in ()` is no SQL: a query without rows is. */
  static ofList(values: readonly SqlValue[]): SqlFragment {
    if (values.length === 0) {
      return new SqlFragment([{ kind: "nothing" }]);
    }
    return new SqlFragment([text("("), ...listed(values.map(partsOf)), text(")")]);
  }

  /** `values (…), (…)` with the properties `columns` of each row. */
  static ofRows(rows: readonly object[], columns: readonly string[]): SqlFragment {
    if (rows.length === 0 || columns.length === 0) {
      throw new SqlError("a list of values has a row and a column at least", "ERR_SQL_PARAMETER");
    }
    const all = rows.map((row): readonly Part[] => {
      const properties = new Map<string, unknown>(Object.entries(row));
      const values = columns.map((name): readonly Part[] => [
        { kind: "value", value: parameterOf(properties.get(name), name) },
      ]);
      return [text("("), ...listed(values), text(")")];
    });
    return new SqlFragment([text("values "), ...listed(all)]);
  }

  static joined(pieces: readonly SqlFragment[], separator: SqlFragment): SqlFragment {
    return new SqlFragment(between(pieces.map((piece) => piece.#parts), separator.#parts));
  }

  static partsIn(fragment: SqlFragment): readonly Part[] {
    return fragment.#parts;
  }

  /** The text and the values for a database. */
  render(dialect: Dialect): Rendered {
    const most = dialect === "sqlite" ? MOST_OF_SQLITE : MOST_VALUES;
    const values: Parameter[] = [];
    let query = "";
    for (const part of this.#parts) {
      if (part.kind === "text") {
        query += part.text;
      } else if (part.kind === "value") {
        values.push(part.value);
        query += dialect === "postgres" ? `$${values.length}` : "?";
      } else if (part.kind === "name") {
        query += dialect === "mysql" ? `\`${part.name}\`` : `"${part.name}"`;
      } else {
        query += nothingAfter(query, dialect);
      }
    }
    if (values.length > most) {
      throw new SqlError(`a query has ${most} parameters at most`, "ERR_SQL_PARAMETER");
    }
    return { text: query, values };
  }
}

/** What comes after the `in` that ends `query` when its list is empty: `in` is false with it, and `not in` true. */
function nothingAfter(query: string, dialect: Dialect): string {
  if (dialect === "postgres") {
    // The rows of a query without rows are texts there, which it compares with no number. This is of any type: the
    // comparison with null alone gives null.
    return NOT_IN.test(query) ? "(null) is null" : "(null) is not null";
  }
  return `(select null${dialect === "mysql" ? " from dual" : ""} where 1 = 0)`;
}

function text(written: string): Part {
  return { kind: "text", text: written };
}

/** The pieces one after another, with `separator` between them. */
function between(pieces: readonly (readonly Part[])[], separator: readonly Part[]): Part[] {
  return pieces.flatMap((piece, at) => at === 0 ? [...piece] : [...separator, ...piece]);
}

function listed(pieces: readonly (readonly Part[])[]): Part[] {
  return between(pieces, [text(", ")]);
}

/** A list inside a query is one parameter, which has no place for the text of a fragment. */
function parameterIn(value: SqlValue): Parameter {
  if (value instanceof SqlFragment) {
    throw new SqlError("a list of values has a fragment", "ERR_SQL_PARAMETER");
  }
  return Array.isArray(value) ? new ListValue(value.map(parameterIn)) : value;
}

function partsOf(value: SqlValue): readonly Part[] {
  return value instanceof SqlFragment
    ? SqlFragment.partsIn(value)
    : [{ kind: "value", value: parameterIn(value) }];
}
