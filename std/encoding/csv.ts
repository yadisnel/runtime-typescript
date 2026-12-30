// CSV (027 FR-003): the rows of RFC 4180 as values of a type, which each row is checked against.

import type { Bytes } from "../bytes/bytes.ts";
import { madeOfTexts, requiredNames, ValidationError } from "../web/texts.ts";
import { cellOf, type Form, quoted } from "./csv_cells.ts";
import { type Part, type Row, rowAt } from "./csv_rows.ts";
import { malformed } from "./errors.ts";
import { fieldKeys, fieldValues } from "./native.ts";

/** How the rows and the columns of a CSV text are written. */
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

/** The place of the first row of a text. */
function startOf(text: string): number {
  return text.charCodeAt(0) === BYTE_ORDER_MARK ? 1 : 0;
}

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

  /** The row of `part` at `at`, or `null` when only more text would tell where it ends. */
  row(part: Part, at: number, isWhole: boolean): Row | null {
    return rowAt(part, at, this.#form, isWhole);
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

/**
 * The values of the rows of a text. The error of the rows that are no `T` has the issues of all of them.
 * @example
 * ```ts
 * interface Row { name: string; age: number }
 * const rows = csv.parse<Row>("name,age\nAda,36\nGrace,45\n");
 * console.log(rows.length); // 2
 * console.log(rows[0]?.name); // Ada
 * ```
 */
export function parse<T>(text: string | Bytes, options: CsvOptions<T> = {}): T[] {
  const source = typeof text === "string" ? text : text.toText(true);
  const part = { text: source, before: 0 };
  const reader = new Reader<T>(options);
  const values: T[] = [];
  const issues: ValidationError["issues"][number][] = [];
  let at = startOf(source);
  while (at < source.length) {
    const row = reader.row(part, at, true);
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

/**
 * The values of the rows of `source`, whose bytes are UTF-8. Each one is read when it is asked for.
 * @example
 * ```ts
 * interface Row { name: string }
 * const source = new Blob(["name\nAda\nGrace\n"]).stream();
 * for await (const row of csv.reader<Row>(source)) {
 *   console.log(row.name);
 * }
 * ```
 */
export function reader<T>(
  source: ReadableStream<Uint8Array>,
  options: CsvOptions<T> = {},
): AsyncIterable<T> {
  return valuesOf(source, new Reader<T>(options), options.columns);
}

async function* valuesOf<T>(
  source: ReadableStream<Uint8Array>,
  reader: Reader<T>,
  columns: readonly string[] | undefined,
): AsyncGenerator<T, void, void> {
  let before = 0;
  /** The start of a row whose end is in another chunk. */
  let open = "";
  for await (const chunk of textsOf(source)) {
    const text = open + chunk;
    // The last chunk is the only one with nothing.
    const isWhole = chunk === "";
    let at = before === 0 ? startOf(text) : 0;
    while (at < text.length) {
      const row = reader.row({ text, before }, at, isWhole);
      if (row === null) {
        break;
      }
      at = row.end;
      if (!row.isBlank && !reader.tookHeader(row, columns)) {
        yield reader.value(row);
      }
    }
    open = text.slice(at);
    before += at;
  }
}

/** The texts of the chunks of `source`, and then one with nothing. */
async function* textsOf(source: ReadableStream<Uint8Array>): AsyncGenerator<string, void, void> {
  const decoder = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true });
  for await (const chunk of source) {
    const text = decoder.decode(chunk, { stream: true });
    if (text !== "") {
      yield text;
    }
  }
  // It throws when the bytes end inside a character.
  yield decoder.decode();
}

/** What writes the lines of some rows. */
class Writer<T> {
  readonly #form: Form;
  readonly #names = fieldKeys<T>();
  readonly #required = new Set(requiredNames<T>());
  readonly #columns: readonly string[];
  readonly #hasHeader: boolean;

  constructor(options: CsvOptions<T>) {
    this.#form = formOf(options);
    this.#columns = options.columns ?? this.#names;
    this.#hasHeader = options.header ?? true;
  }

  /** The line with the names of the columns, or nothing when `header` is `false`. */
  header(): string {
    return this.#hasHeader ? this.#line(this.#columns.map((name) => quoted(name, this.#form))) : "";
  }

  row(row: T): string {
    const values = fieldValues<T>(row);
    return this.#line(
      this.#columns.map((name) =>
        cellOf(name, values[this.#names.indexOf(name)], this.#form, this.#required.has(name))),
    );
  }

  #line(cells: readonly string[]): string {
    const { delimiter, quote } = this.#form;
    // A line with nothing is no row.
    return `${cells.join(delimiter) || quote + quote}\r\n`;
  }
}

/**
 * The text of some rows, each with its end of line, after one with the names of the columns unless `header` is `false`.
 * @example
 * ```ts
 * const text = csv.stringify([{ name: "Ada", age: 36 }]);
 * console.log(text.startsWith("name,age")); // true
 * ```
 */
export function stringify<T>(rows: Iterable<T>, options: CsvOptions<T> = {}): string {
  const writer = new Writer<T>(options);
  const lines = [writer.header()];
  for (const row of rows) {
    lines.push(writer.row(row));
  }
  return lines.join("");
}

/**
 * A stream that takes rows and gives the bytes of the text that `stringify` makes of them.
 * @example
 * ```ts
 * interface Row { name: string }
 * function download(rows: ReadableStream<Row>): Response {
 *   return new Response(rows.pipeThrough(csv.writer<Row>()));
 * }
 * ```
 */
export function writer<T>(options: CsvOptions<T> = {}): TransformStream<T, Uint8Array> {
  const lines = new Writer<T>(options);
  const encoder = new TextEncoder();
  return new TransformStream<T, Uint8Array>({
    start(controller) {
      const header = lines.header();
      if (header !== "") {
        controller.enqueue(encoder.encode(header));
      }
    },
    transform(row, controller) {
      controller.enqueue(encoder.encode(lines.row(row)));
    },
  });
}
