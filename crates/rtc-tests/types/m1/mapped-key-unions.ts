// A mapped type indexed by all its keys is a union with a member for each key, also when its keys wait for a type
// parameter.
type Branch<T extends { [K in keyof T]: Promise<unknown> }> = {
  [K in keyof T & string]: { readonly key: K; readonly value: Awaited<T[K]> };
}[keyof T & string];

declare function first<T extends { [K in keyof T]: Promise<unknown> }>(branches: T): Promise<Branch<T>>;

type Entry<T> = { [K in keyof T]: { name: K; held: T[K] } }[keyof T];

declare function entry<T>(value: T): Entry<T>;

declare function named<T, K extends keyof T>(value: T, name: K): { [P in K]: { name: P; held: T[P] } }[K];

export async function told(count: Promise<number>, text: Promise<string>): Promise<string> {
  const one = await first({ count, text });
  if (one.key === "count") {
    const wrong: string = one.value;
    return wrong + one.value.toFixed(1);
  }
  const wrong: number = one.value;
  return one.value.toUpperCase() + wrong;
}

export function entries(): number {
  const one = entry({ size: 1, label: "a" });
  const other: { name: "size"; held: string } = one;
  if (one.name === "label") {
    return one.held.length + other.held.length;
  }
  return one.held + one.held.length;
}

export function chosen(which: "size" | "label"): number {
  const one = named({ size: 1, label: "a", more: true }, which);
  if (one.name === "size") {
    return one.held;
  }
  return one.held;
}

export function through<T>(value: T): Entry<T> {
  const one: Entry<T> = entry(value);
  return one;
}
