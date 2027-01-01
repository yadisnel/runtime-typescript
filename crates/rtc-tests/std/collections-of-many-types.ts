// Collections of several types in one program. By their types alone, one could be another whose keys or values are held
// in another way: the code for that one is never run.

/** The calls of a function, whose arguments are a tuple. */
class Calls<A extends unknown[]> {
  readonly all: A[] = [];

  note(...a: A): void {
    this.all.push(a);
  }
}

function callsOf<A extends unknown[]>(_: (...a: A) => unknown): Calls<A> {
  return new Calls<A>();
}

type Json = null | boolean | number | string | Json[] | Members;

class Members {
  readonly #members: Map<string, Json>;

  constructor(members: Map<string, Json>) {
    this.#members = members;
  }

  values(): unknown[] {
    const values: unknown[] = [];
    for (const value of this.#members.values()) {
      values.push(value);
    }
    return values;
  }
}

interface Entry {
  value: number;
}

const byArguments = new Map<[number], Entry>();
const marks = new WeakMap<object, Uint8Array>();

function mark(held: unknown, bytes: Uint8Array): void {
  if (typeof held === "object" && held !== null) {
    marks.set(held, bytes);
  }
}

type Code = "min" | "max";
type Messages = Partial<Record<Code, string>>;

const english: Messages = { min: "too small" };
const tables = new Map<string, Messages>([["en", english]]);
const listeners = new Map<string, { name: string }[]>();

function messages(tag: string, table: Partial<Record<Code, string>>): void {
  tables.set(tag, { ...tables.get(tag), ...table });
}

export function run(): string {
  const calls = callsOf((a: number, b: number) => a + b);
  calls.note(1, 2);
  const squares = new Map<number, number>([[2, 4], [3, 9]]);
  let sum = 0;
  for (const pair of squares) {
    sum += pair[1];
  }
  const members = new Members(new Map<string, Json>([["id", 1], ["tags", ["x", "y"]]]));
  const one: [number] = [4];
  byArguments.set(one, { value: 8 });
  const held = { name: "held" };
  mark(held, new Uint8Array([1, 2, 3]));
  messages("es", { min: "es poco" });
  listeners.set("es", [{ name: "first" }]);
  const entries = [...tables.entries()].map(([tag, { min, max }]) => `${tag}: ${min}, ${max}`);
  return [
    `${calls.all.length} ${calls.all[0]?.join("+")} ${sum}`,
    JSON.stringify(members.values()),
    `${byArguments.get(one)?.value} ${marks.get(held)?.length}`,
    ...entries,
    `${listeners.get("es")?.[0]?.name}`,
  ].join("\n");
}
