import { tryValidate, ValidationError, validate } from "rt:validate";

// Every problem of a value with its path, its code and its parameters (048 FR-004).

interface Item {
  id: i32;
  "a/b~c": string;
  size?: u8;
}

type Shape = { kind: "circle"; radius: number } | { kind: "square"; side: i32 };

interface Order {
  items: Item[];
  state: "open" | "closed";
  shape: Shape;
  pair: [string, number];
  note: string | null;
  mixed: string | number[];
  many: string | boolean;
}

interface Chain {
  next?: Chain;
}

function issues<T>(value: unknown): string {
  const result = tryValidate<T>(value);
  if (result.ok) {
    return "ok";
  }
  const shown = result.error.issues.map((i) => `${i.path} ${i.code} [${i.params.expected}] [${i.params.received}]`);
  return shown.join("\n");
}

const WRONG = `{
  "items": [{"id": 1.5, "a/b~c": 2, "size": 256}, 3, {"a/b~c": "x", "size": null}],
  "state": "lost", "shape": {"kind": "square", "side": "a"}, "pair": ["a"],
  "note": 1, "mixed": [1, "b"], "many": {}
}`;

export function run(): string {
  const lines = [issues<Order>(JSON.parse(WRONG)), "--", issues<Order>(null), issues<Order>([]), issues<i32>("a")];
  lines.push(issues<Shape>(JSON.parse('{"kind":"oval"}')), issues<Shape>(JSON.parse('{"kind":"circle"}')));
  lines.push(issues<string[]>({}), issues<[string]>(["a", "b"]), issues<true>(false), issues<null>(undefined));
  const chain: Chain = {};
  chain.next = chain;
  const deep = tryValidate<Chain>(chain);
  const last = deep.ok ? undefined : deep.error.issues[0];
  lines.push(`${last?.path.length} ${last?.code} ${last?.params.expected}`);
  const many = tryValidate<string[]>(Array.from({ length: 150 }, () => 1));
  lines.push(`${many.ok ? 0 : many.error.issues.length}`);
  try {
    validate<Item>(JSON.parse('{"id":"a"}'));
  } catch (error) {
    if (error instanceof ValidationError) {
      lines.push(error.name, error.code, error.message);
    }
  }
  return lines.join("\n");
}
