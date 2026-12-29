// CSV (027 FR-003): the rows of RFC 4180 as values of a type, which each row is checked against.

import type { Bytes } from "../bytes/bytes.ts";
import { madeOfTexts, requiredNames, ValidationError } from "../web/texts.ts";
import { cellOf, type Form, quoted } from "./csv_cells.ts";
import { type Row, rowAt } from "./csv_rows.ts";
import { malformed } from "./errors.ts";
import { fieldKeys, fieldValues } from "./native.ts";

export interface CsvOptions<T> {
  /** The character between two fields, a comma unless it is given. */
  delimiter?: string;
  /** The character around a field with any text, `"` unless it is given. */
  quote?: string;
  /** Whether the first row has the names of the columns. It has them unless `columns` is given. */
  header?: boolean;
  /** The properties of the columns, in place of the names of the header. */
  columns?: readonly (keyof T & string)[];
  /** Whether the fields without quotes lose the white space at their ends. */
  trim?: boolean;
}

const BYTE_ORDER_MARK = 0xfeff;

function characterOf(option: string | undefined, usual: string): string {
  const text = option ?? usual;
  if (text.length !== 1 || text === "\r" || text === "\n") {
    throw malformed(`The delimiter and the quote are one character, and not "${text}"`, "ERR_CSV");
  }
  return text;
}

function formOf<T>(options: CsvOptions<T>): Form {
  const form = {
    delimiter: characterOf(options.delimiter, ","),
    quote: characterOf(options.quote, "\""),
    trim: options.trim ?? false,
  };
  if (form.delimiter === form.quote) {
    throw malformed("The delimiter and the quote are the same character", "ERR_CSV");
  }
  return form;
}

/** What makes values of the rows of a text. */
class Reader<T> {
  readonly #form: Form;
  readonly #required = new Set(requiredNames<T>());
  /** Whether the next row has the names of the columns. */
  #isHeader: boolean;
  #columns: readonly string[];
  /** How many rows it has made. */
  #count = 0;

  constructor(options: CsvOptions<T>) {
    this.#form = formOf(options);
    this.#isHeader = options.header ?? options.columns === undefined;
    this.#columns = options.columns ?? fieldKeys<T>();
  }

  /** The row of `text` at `at`, or `null` when only more text would tell where it ends. */
  row(text: string, at: number, isWhole: boolean): Row | null {
    return rowAt(text, at, this.#form, isWhole);
  }

  /** Reads the names of the columns, and says whether `row` had them. */
  tookHeader(row: Row, names: readonly string[] | undefined): boolean {
    if (!this.#isHeader) {
      return false;
    }
    this.#isHeader = false;
    this.#columns = names ?? row.fields;
    return true;
  }

  /** The value of a row, whose issues have its place among them at the start of their path. */
  value({ fields, bare, start }: Row): T {
    const place = this.#count;
    this.#count += 1;
    if (fields.length !== this.#columns.length) {
      throw malformed(
        `The row ${place} has ${fields.length} fields and there are ${this.#columns.length} columns, at position ${start}`,
        "ERR_CSV",
      );
    }
    const names: string[] = [];
    const texts: string[] = [];
    this.#columns.forEach((name, at) => {
      const text = fields[at] ?? "";
      // Nothing between two delimiters is no value for a property that may have none.
      if (text !== "" || !bare[at] || this.#required.has(name)) {
        names.push(name);
        texts.push(text);
      }
    });
    try {
      return madeOfTexts<T>(names, texts);
    } catch (error) {
      if (error instanceof ValidationError) {
        const issues = error.issues.map((issue) => ({ ...issue, path: `/${place}${issue.path}` }));
        throw new ValidationError(issues);
      }
      throw error;
    }
  }
}

/** The values of the rows of a text. The error of the rows that are no `T` has the issues of all of them. */
export function parse<T>(text: string | Bytes, options: CsvOptions<T> = {}): T[] {
  const source = typeof text === "string" ? text : text.toText(true);
  const reader = new Reader<T>(options);
  const values: T[] = [];
  const issues: ValidationError["issues"][number][] = [];
  let at = source.charCodeAt(0) === BYTE_ORDER_MARK ? 1 : 0;
  while (at < source.length) {
    const row = reader.row(source, at, true);
    if (row === null) {
      break;
    }
    at = row.end;
    if (row.isBlank || reader.tookHeader(row, options.columns)) {
      continue;
    }
    try {
      values.push(reader.value(row));
    } catch (error) {
      if (!(error instanceof ValidationError)) {
        throw error;
      }
      issues.push(...error.issues);
    }
  }
  if (issues.length > 0) {
    throw new ValidationError(issues);
  }
  return values;
}

/** The text of some rows, each with its end of line, after one with the names of the columns unless `header` is `false`. */
export function stringify<T>(rows: Iterable<T>, options: CsvOptions<T> = {}): string {
  const form = formOf(options);
  const names = fieldKeys<T>();
  const columns: readonly string[] = options.columns ?? names;
  const required = new Set(requiredNames<T>());
  const lines: string[] = [];
  const add = (cells: readonly string[]): void => {
    // A line with nothing is no row.
    const line = cells.join(form.delimiter);
    lines.push(line === "" ? form.quote + form.quote : line, "\r\n");
  };
  if (options.header ?? true) {
    add(columns.map((name) => quoted(name, form)));
  }
  for (const row of rows) {
    const values = fieldValues<T>(row);
    add(columns.map((name) => cellOf(name, values[names.indexOf(name)], form, required.has(name))));
  }
  return lines.join("");
}
