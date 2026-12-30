// Runs the cases of a file of Wycheproof, for the programs `web-crypto-vectors-*.ts`.
type Bytes = Uint8Array<ArrayBuffer>;

/** A case of a file with what its group says. */
export class Case {
  readonly #fields: Map<string, unknown>;

  constructor(group: Map<string, unknown>, test: unknown) {
    this.#fields = new Map([...group, ...fieldsOf(test)]);
  }

  text(name: string): string {
    const value = this.#fields.get(name);
    if (typeof value !== "string") {
      throw new Error(`no text ${name}`);
    }
    return value;
  }

  number(name: string): number {
    const value = this.#fields.get(name);
    if (typeof value !== "number") {
      throw new Error(`no number ${name}`);
    }
    return value;
  }

  hex(name: string): Bytes {
    return bytesOf(this.text(name));
  }

  /** The fields of a JSON Web Key. */
  key(name: string): JsonWebKey {
    const key: JsonWebKey = {};
    for (const [field, value] of fieldsOf(this.#fields.get(name))) {
      if (typeof value !== "string") {
        continue;
      }
      if (field === "kty" || field === "crv" || field === "x" || field === "y" || field === "d") {
        key[field] = value;
      }
    }
    return key;
  }
}

export function bytesOf(hex: string): Bytes {
  const bytes = new Uint8Array(hex.length / 2);
  for (let at = 0; at < bytes.length; at++) {
    bytes[at] = Number.parseInt(hex.slice(at * 2, at * 2 + 2), 16);
  }
  return bytes;
}

export function isEqual(some: ArrayBuffer, other: Bytes): boolean {
  const bytes = new Uint8Array(some);
  return bytes.length === other.length && bytes.every((byte, at) => byte === other[at]);
}

function fieldsOf(value: unknown): Map<string, unknown> {
  if (typeof value !== "object" || value === null) {
    throw new Error("no object");
  }
  return new Map(Object.entries(value));
}

function listOf(value: unknown): unknown[] {
  if (!Array.isArray(value)) {
    throw new Error("no list");
  }
  const items: unknown[] = [];
  for (const item of value) {
    items.push(item);
  }
  return items;
}

/** The end of a case that asks for what the standard does not have. */
export const NOT_OFFERED = "not offered";
/** The end of a case that another test runs. */
export const TOO_LONG = "too long";

export function said(isValid: boolean): string {
  return isValid ? "valid" : "invalid";
}

/** What `verdict` says of `test`; the name of the error that it throws. */
async function endOf(test: Case, verdict: (test: Case) => Promise<string>): Promise<string> {
  try {
    return await verdict(test);
  } catch (error) {
    if (error instanceof DOMException) {
      return error.name;
    }
    throw error;
  }
}

/** Runs the cases of `file`. */
export async function suite(
  name: string,
  file: string,
  verdict: (test: Case) => Promise<string>,
): Promise<string> {
  const counts = new Map<string, number>();
  const wrong: number[] = [];
  for (const item of listOf(fieldsOf(JSON.parse(file)).get("testGroups"))) {
    const group = fieldsOf(item);
    const tests = listOf(group.get("tests"));
    group.delete("tests");
    for (const test of tests) {
      const given = new Case(group, test);
      const got = await endOf(given, verdict);
      counts.set(got, (counts.get(got) ?? 0) + 1);
      const expected = given.text("result");
      const isJudged = expected !== "acceptable" && got !== NOT_OFFERED && got !== TOO_LONG;
      if (isJudged && (expected === "valid") !== (got === "valid")) {
        wrong.push(given.number("tcId"));
      }
    }
  }
  const ends = [...counts].sort(([a], [b]) => (a < b ? -1 : 1)).map(([end, count]) => `${count} ${end}`);
  return `${name}: ${ends.join(", ")}; wrong: ${wrong.length === 0 ? "none" : wrong.join(" ")}`;
}
