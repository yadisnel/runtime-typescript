// The values of an entry as JSON (038 FR-003, FR-005). An entry is written whatever its fields have: what JSON has no
// text for gets one that says what it was.

const REDACTED = "\"[redacted]\"";
const CYCLE = "\"[cycle]\"";
const TOO_DEEP = "\"[...]\"";
/** The levels of objects that are written. */
const MAX_DEPTH = 16;

/** Writes the values of one entry. */
export class ValueWriter {
  /** The objects being written, the outermost first. */
  readonly #open: object[] = [];
  /** The names of the fields that are not shown, in lower case. */
  readonly #hidden: ReadonlySet<string>;

  constructor(hidden: ReadonlySet<string>) {
    this.#hidden = hidden;
  }

  /** The value of a field with a name. */
  field(name: string, value: unknown): string {
    return this.#hidden.has(name.toLowerCase()) ? REDACTED : this.value(value);
  }

  value(value: unknown): string {
    const held = value;
    if (typeof value === "string") {
      return JSON.stringify(value);
    }
    if (typeof value === "number") {
      // An integer of 64 bits may have digits that a `number` does not.
      return Number.isFinite(value) ? String(held) : `"${value}"`;
    }
    if (typeof value === "boolean" || typeof value === "bigint" || value === null) {
      return String(value);
    }
    if (typeof value === "object") {
      return this.#object(value);
    }
    return typeof value === "function" ? "\"[function]\"" : JSON.stringify(String(value));
  }

  #object(value: object): string {
    if (this.#open.includes(value)) {
      return CYCLE;
    }
    if (this.#open.length >= MAX_DEPTH) {
      return TOO_DEEP;
    }
    this.#open.push(value);
    const text = this.#held(value);
    this.#open.pop();
    return text;
  }

  #held(value: object): string {
    if (value instanceof Date) {
      return Number.isNaN(value.getTime()) ? "null" : `"${value.toISOString()}"`;
    }
    if (value instanceof Error) {
      return this.#error(value);
    }
    if (value instanceof Uint8Array) {
      return `"[${value.length} bytes]"`;
    }
    if (Array.isArray(value)) {
      const values: readonly unknown[] = value;
      return `[${values.map((item) => this.value(item)).join(",")}]`;
    }
    if (value instanceof Set) {
      const values: unknown[] = [...value.values()];
      return `[${values.map((item) => this.value(item)).join(",")}]`;
    }
    if (value instanceof Map) {
      const names = [...value.keys()].map((key) => String(key));
      return this.#fields(names, [...value.values()]);
    }
    return this.#fields(Object.keys(value), Object.values(value));
  }

  #fields(names: readonly string[], values: readonly unknown[]): string {
    const parts: string[] = [];
    for (const [at, name] of names.entries()) {
      const value = values[at];
      if (value !== undefined) {
        parts.push(`${JSON.stringify(name)}:${this.field(name, value)}`);
      }
    }
    return `{${parts.join(",")}}`;
  }

  #error(error: Error): string {
    return this.#fields(
      ["name", "message", "code", "stack", "cause"],
      [error.name, error.message, error.code, error.stack, error.cause],
    );
  }
}
