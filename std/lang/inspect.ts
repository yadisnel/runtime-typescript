// The text that `console` gives a value (`contracts/language/api-globals.md`): that of `util.inspect` of Node with its
// options by default.

/** The levels of objects that are written inside a value; those under them are `[Object]`. */
const MAX_DEPTH = 2;
/** The width that a value tries to fit in. */
const LINE = 80;
/** How many levels of objects a line may have. */
const LEVELS_IN_LINE = 3;
/** The elements written of a list. */
const MAX_ELEMENTS = 100;
/** A list with more elements than these is written in columns. */
const FEW = 6;
const MAX_COLUMNS = 15;
const SEPARATOR = 2;
/** The errors that a stack has after the first one, each one the cause of the one before. */
const MAX_CAUSES = 8;

/** Whether `name` is written without quotes as a key. */
function isPlainName(name: string): boolean {
  for (let at = 0; at < name.length; at += 1) {
    const letter = name.charAt(at);
    const isLetter =
      (letter >= "a" && letter <= "z") || (letter >= "A" && letter <= "Z") || letter === "_";
    if (!isLetter && (at === 0 || letter < "0" || letter > "9")) {
      return false;
    }
  }
  return name !== "";
}

/** A text between the quotes that need the fewest escapes. */
function quoted(text: string): string {
  let quote = "'";
  if (text.includes("'")) {
    if (!text.includes('"')) {
      quote = '"';
    } else if (!text.includes("`") && !text.includes("${")) {
      quote = "`";
    }
  }
  let out = quote;
  for (const point of text) {
    out += escaped(point, quote);
  }
  return out + quote;
}

function escaped(point: string, quote: string): string {
  if (point === quote || point === "\\") {
    return `\\${point}`;
  }
  const code = point.codePointAt(0) ?? 0;
  if (code >= 0xd800 && code <= 0xdfff) {
    return `\\u${code.toString(16)}`;
  }
  if (code >= 0x20 && (code < 0x7f || code > 0x9f)) {
    return point;
  }
  switch (point) {
    case "\b":
      return "\\b";
    case "\t":
      return "\\t";
    case "\n":
      return "\\n";
    case "\f":
      return "\\f";
    case "\r":
      return "\\r";
    default:
      return `\\x${code.toString(16).toUpperCase().padStart(2, "0")}`;
  }
}

/** The text of a value that is no object, as it is inside another one. */
export function scalarText(value: unknown): string {
  if (typeof value === "string") {
    return quoted(value);
  }
  if (typeof value === "bigint") {
    return `${value}n`;
  }
  return Object.is(value, -0) ? "-0" : String(value);
}

/** Whether nothing is written inside an object. */
function isEmpty(value: object, hasLengths: boolean): boolean {
  if (Array.isArray(value)) {
    return value.length === 0 && !hasLengths;
  }
  if (value instanceof Map || value instanceof Set) {
    return value.size === 0;
  }
  return Object.keys(value).length === 0;
}

/** What stands for an object under the last level that is written. */
function kindOf(value: object): string {
  if (Array.isArray(value)) {
    return "[Array]";
  }
  return value instanceof Map ? "[Map]" : value instanceof Set ? "[Set]" : "[Object]";
}

/** The last of the errors that caused `error`, one after the other, or itself: as many as its stack has. */
function lastCause(error: Error): Error {
  let last = error;
  for (let level = 0; level < MAX_CAUSES && last.cause instanceof Error; level += 1) {
    last = last.cause;
  }
  return last;
}

/** Writes one value. */
export class Inspector {
  /** The objects being written, the outermost first. */
  readonly #open: object[] = [];
  /** Those that hold themselves, in the order they were found. */
  readonly #circular: object[] = [];
  #indentation = 0;
  /** The level of the last object with something in it that was begun. */
  #level = 0;
  readonly #depth: number;
  /** Whether the length of a list is written with its elements, as `%o` asks for. */
  readonly #hasLengths: boolean;

  constructor(depth: number = MAX_DEPTH, hasLengths: boolean = false) {
    this.#depth = depth;
    this.#hasLengths = hasLengths;
  }

  text(value: unknown, level: number): string {
    if (typeof value === "function") {
      return "[Function (anonymous)]";
    }
    if (typeof value !== "object" || value === null) {
      return scalarText(value);
    }
    if (this.#open.includes(value)) {
      if (!this.#circular.includes(value)) {
        this.#circular.push(value);
      }
      return `[Circular *${this.#circular.indexOf(value) + 1}]`;
    }
    return this.#object(value, level);
  }

  #object(value: object, level: number): string {
    if (value instanceof Date) {
      return Number.isNaN(value.getTime()) ? "Invalid Date" : value.toISOString();
    }
    if (value instanceof Error) {
      return this.#error(value, level);
    }
    if (level > this.#depth && !isEmpty(value, this.#hasLengths)) {
      return kindOf(value);
    }
    this.#open.push(value);
    if (!isEmpty(value, this.#hasLengths)) {
      this.#level = level;
    }
    let text: string;
    if (Array.isArray(value)) {
      text = this.#list(value, level);
    } else if (value instanceof Map) {
      text = this.#map(value, level);
    } else if (value instanceof Set) {
      text = this.#set(value, level);
    } else {
      text = this.#fields(value, level);
    }
    return this.#closed(value, text);
  }

  /** The text of the last object that was begun, with its number when it holds itself. */
  #closed(value: object, text: string): string {
    this.#open.pop();
    const at = this.#circular.indexOf(value);
    return at < 0 ? text : `<ref *${at + 1}> ${text}`;
  }

  /** The stack, which has the errors that caused this one, and what caused the last of them when it is no error. */
  #error(error: Error, level: number): string {
    const written = error.stack ?? `${error.name}: ${error.message}`;
    const stack = written.replaceAll("\n", `\n${" ".repeat(this.#indentation)}`);
    const shown = stack.includes("\n") ? stack : `[${stack}]`;
    const last = lastCause(error);
    if (last.cause instanceof Error || !("cause" in last)) {
      return shown;
    }
    this.#open.push(error);
    this.#level = level;
    const parts = [`[cause]: ${this.#held(last.cause, level)}`];
    return this.#closed(error, this.#braced(parts, `${shown} {`, level));
  }

  /** The text of what an object holds, two columns further in. */
  #held(value: unknown, level: number): string {
    this.#indentation += 2;
    const text = this.text(value, level + 1);
    this.#indentation -= 2;
    return text;
  }

  #list(values: readonly unknown[], level: number): string {
    if (values.length === 0 && !this.#hasLengths) {
      return "[]";
    }
    const parts: string[] = [];
    let areNumbers = true;
    for (const value of values.slice(0, MAX_ELEMENTS)) {
      parts.push(this.#held(value, level));
      areNumbers = areNumbers && (typeof value === "number" || typeof value === "bigint");
    }
    const more = values.length - parts.length;
    if (more > 0) {
      parts.push(`... ${more} more item${more > 1 ? "s" : ""}`);
    }
    if (this.#hasLengths) {
      parts.push(`[length]: ${values.length}`);
      areNumbers = areNumbers && more > 1;
    }
    const count = parts.length > MAX_ELEMENTS ? parts.length - 1 : parts.length;
    const rows = parts.length > FEW ? this.#inColumns(parts, count, areNumbers) : parts;
    return this.#joined(rows, "[", "]", level, rows.length === parts.length);
  }

  #map(map: ReadonlyMap<unknown, unknown>, level: number): string {
    const values = [...map.values()];
    const parts = [...map.keys()].map(
      (key, at) => `${this.#held(key, level)} => ${this.#held(values[at], level)}`,
    );
    return this.#braced(parts, `Map(${map.size}) {`, level);
  }

  #set(set: Set<unknown>, level: number): string {
    const parts: string[] = [];
    for (const value of set) {
      parts.push(this.#held(value, level));
    }
    return this.#braced(parts, `Set(${set.size}) {`, level);
  }

  #fields(value: object, level: number): string {
    const names = Object.keys(value);
    const values: unknown[] = Object.values(value);
    const parts = names.map(
      (name, index) => `${isPlainName(name) ? name : quoted(name)}: ${this.#held(values[index], level)}`,
    );
    return this.#braced(parts, "{", level);
  }

  #braced(parts: string[], open: string, level: number): string {
    return parts.length === 0 ? `${open}}` : this.#joined(parts, open, "}", level, true);
  }

  /** The parts in one line when they fit and few levels are in them, and else each one in its own. */
  #joined(
    parts: readonly string[],
    open: string,
    close: string,
    level: number,
    mayBeLine: boolean,
  ): string {
    if (mayBeLine && this.#level - level < LEVELS_IN_LINE) {
      const start = parts.length + this.#indentation + open.length + 10;
      const width = parts.reduce((sum, part) => sum + part.length, parts.length + start);
      const line = `${open} ${parts.join(", ")} ${close}`;
      if (width <= LINE && !line.includes("\n")) {
        return line;
      }
    }
    const margin = `\n${" ".repeat(this.#indentation)}`;
    return `${open}${margin}  ${parts.join(`,${margin}  `)}${margin}${close}`;
  }

  /** The first `count` parts in rows of columns of their widths; the part after them stays alone. */
  #inColumns(parts: string[], count: number, isAtRight: boolean): string[] {
    const widths = parts.slice(0, count).map((part) => part.length);
    const widest = widths.reduce((most, width) => Math.max(most, width), 0);
    const total = widths.reduce((sum, width) => sum + width + SEPARATOR, 0);
    const column = widest + SEPARATOR;
    if (column * 3 + this.#indentation >= LINE || (total / column <= 5 && widest > 6)) {
      return parts;
    }
    // Rows about as high as they are wide: a character is 2.5 times higher than wide.
    const biased = Math.max(column - 3 - Math.sqrt(column - total / parts.length), 1);
    const columns = Math.min(
      Math.round(Math.sqrt(2.5 * biased * count) / biased),
      Math.floor((LINE - this.#indentation) / column),
      LEVELS_IN_LINE * 4,
      MAX_COLUMNS,
    );
    if (columns <= 1) {
      return parts;
    }
    const room: number[] = [];
    for (let first = 0; first < columns; first += 1) {
      let most = 0;
      for (let at = first; at < count; at += columns) {
        most = Math.max(most, widths[at] ?? 0);
      }
      room.push(most + SEPARATOR);
    }
    const rows: string[] = [];
    for (let first = 0; first < count; first += columns) {
      const row = parts.slice(first, Math.min(first + columns, count));
      const last = row.length - 1;
      rows.push(row.map((part, at) => {
        const width = room[at] ?? 0;
        if (at === last) {
          return isAtRight ? part.padStart(width - SEPARATOR) : part;
        }
        return isAtRight ? `${part}, `.padStart(width) : `${part}, `.padEnd(width);
      }).join(""));
    }
    return rows.concat(parts.slice(count));
  }
}
