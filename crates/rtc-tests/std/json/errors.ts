// The problems of a text that is no value of the type, each with its path (026 FR-003, FR-004).
import { json } from "rt:json";
import type { decimal } from "rt:num";
import { type Max, type MaxLength, type MinLength, ValidationError } from "rt:validate";

const lines: string[] = [];

function print(...values: unknown[]): void {
  lines.push(values.map((value) => String(value)).join(" "));
}

interface Created {
  name: string;
  age: i32;
}

interface Address {
  city: string;
  "a/b~c"?: boolean;
}

type Shape = { kind: "circle"; radius: f64 } | { kind: "square"; side: f64 };

interface Everything {
  at: Address;
  tags: string[];
  pair: [string, i64];
  level: "low" | "high";
  shape: Shape;
  either: string | i32 | null;
  one: 1;
  yes: true;
  nothing: null;
  price: decimal;
  short: string & MaxLength<3>;
  many: number[] & MinLength<2>;
  low: f64 & Max<10>;
}

function show(problem: unknown): void {
  if (problem instanceof ValidationError) {
    for (const { path, code, message } of problem.issues) {
      print(`${path === "" ? "(root)" : path}: ${code}: ${message}`);
    }
  } else if (problem instanceof SyntaxError) {
    print(problem.code, problem.message);
  } else {
    print("another error");
  }
}

function attempt(read: () => void): void {
  try {
    read();
    print("read");
  } catch (problem) {
    show(problem);
  }
}

attempt(() => json.parse<Created>('{"name": 3}'));
attempt(() => json.parse<Created>('{"name": "Ana", "age": 1.5}'));
attempt(() => json.parse<Created>('{"name": "Ana", "age": 2147483648}'));
attempt(() => json.parse<Created>("[]"));
attempt(() => json.parse<Created>("null"));
attempt(() => json.parse<string>("3"));
attempt(() => json.parse<f64>("1e999"));
attempt(() =>
  json.parse<Everything>(
    `{
      "at": {"city": false, "a/b~c": 1},
      "tags": ["a", 2, "c", null],
      "pair": ["a"],
      "level": "middle",
      "shape": {"kind": "circle", "radius": "wide"},
      "either": [],
      "one": 2,
      "yes": false,
      "nothing": 0,
      "price": "ten",
      "short": "long",
      "many": [1],
      "low": 11
    }`,
  )
);
attempt(() => json.parse<Shape>('{"kind": "triangle"}'));
attempt(() => json.parse<Shape>('{"radius": 1}'));
attempt(() => json.parse<[string, i32]>('["a", 1, 2]'));
// The length is the only problem of a tuple that has another one.
attempt(() => json.parse<[string, i32]>("[1]"));
attempt(() => json.parse<{ pair: [string, i32] }>('{"pair": [1, "a", 2]}'));
// The last value of a repeated key is the one that counts.
attempt(() => json.parse<Created>('{"name": 3, "name": "Ana", "age": 1}'));
attempt(() => json.parse<Created>('{"name": "Ana", "age": 1, "name": 3}'));
attempt(() => json.parse<Created>('{"name": "Ana",\n "age": }'));
attempt(() => json.parse<Created>('{"name": "Ana", "age": 1} 2'));
attempt(() => json.parse<unknown>("[".repeat(513)));

// A hundred problems at most.
const many = json.tryParse<string[]>(`[${"1,".repeat(150)}1]`);
if (many.isErr() && many.error instanceof ValidationError) {
  print(many.error.issues.length, many.error.issues[99]?.path);
}
print(json.tryParse<i32>("7").unwrapOr(0), json.tryParse<i32>("true").isErr());

export function run(): string {
  return lines.join("\n");
}
