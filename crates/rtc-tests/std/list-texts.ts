// The text of an object that may be an array or a tuple.
function text(value: object): string {
  return `${value}`;
}

function method(value: object): string {
  return value.toString();
}

function any(value: unknown): string {
  return String(value);
}

class Named {
  toString(): string {
    return "named";
  }
}

interface Sized {
  length: number;
}

function sized(value: Sized): string {
  return `${value.length} ${value}`;
}

interface Plain {
  a: number;
}

function plain(value: Plain): string {
  return `${value.toString()} ${value}`;
}

export function run(): string {
  const pair: [string, number] = ["p", 1];
  const nested: unknown[] = [1, [2, ["x", null]], undefined, new Named(), {}];
  const hidden = { a: 1, toString: () => "hidden" };
  const lines = [
    text([1, 2]),
    text([]),
    text(pair),
    text({ a: 1 }),
    text(new Named()),
    method(["a", "b"]),
    method(pair),
    method({}),
    method(new Named()),
    text({ toString: () => "own" }),
    method({ toString: () => "own" }),
    plain({ a: 1 }),
    plain(hidden),
    any(nested),
    any([[1, 2], [3]]),
    any(JSON.parse("[1,[2,{\"a\":3}],null]")),
    sized([4, 5]),
    sized({ length: 7 }),
  ];
  return lines.join("\n");
}
