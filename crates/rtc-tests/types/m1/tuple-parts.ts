// The names that a pattern takes from a union are narrowed together, in a list as in an object.

type Pair = ["one", number] | ["two", string];

export function constant(pair: Pair): number {
  const [kind, value] = pair;
  if (kind === "one") {
    return value + 1;
  }
  return value.length;
}

export function parameter([kind, value]: Pair): number {
  switch (kind) {
    case "one":
      return value + 1;
    case "two":
      return value.length;
  }
}

export function rest(...[kind, value]: Pair): number {
  return kind === "one" ? value + 1 : value.length;
}

export function wrong(pair: Pair): number {
  const [kind, value] = pair;
  return kind === "two" ? value : 0;
}

export function assigned(pair: Pair): number {
  let [kind, value] = pair;
  if (kind === "one") {
    return value;
  }
  kind = "two";
  value = "";
  return 0;
}

export function whole(pair: Pair): void {
  const [kind, ...values] = pair;
  if (kind === "one") {
    const seen: [number] = values;
  }
}

type Held = { kind: "a"; list: [1] } | { kind: "b"; list: [] };

export function none(held: Held): number {
  const { kind, list } = held;
  switch (kind) {
    case "a":
      return list[0];
    case "b":
      return 0;
    default:
      return list;
  }
}

export function each(texts: string[] | []): string {
  const [first, second] = texts;
  if (first === undefined || second === undefined) {
    return "";
  }
  return first + second.trim() + first.trim();
}

export function eachProperty(held: { a?: string; b?: string } | { a: string; b: string }): string {
  const { a, b } = held;
  if (a === undefined || b === undefined) {
    return "";
  }
  return a.trim() + b.trim();
}

export function byPosition(lists: [number] | [string, boolean]): string {
  const { 0: first } = lists;
  return first;
}
