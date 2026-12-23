// A function where an `object` is asked for: it is still the function.

class Point {
  constructor(readonly x: number) {}
}

interface Named {
  held: object;
  other?: object;
}

function double(x: number): number {
  return x * 2;
}

function kind(value: object): string {
  if (typeof value === "function") {
    return "function";
  }
  if (Array.isArray(value)) {
    return `list of ${value.length}`;
  }
  return value instanceof Point ? `point ${value.x}` : typeof value;
}

function same(one: object, other: object): boolean {
  return one === other;
}

function through<T extends object>(value: T): object {
  return value;
}

function valueOfA(value: object): string {
  return "a" in value ? `${value.a}` : "none";
}

export function run(): string {
  const step = 3;
  const add = (x: number): number => x + step;
  const lines: string[] = [];

  const objects: object[] = [double, add, new Point(1), [1, 2], { a: 1 }];
  lines.push(objects.map(kind).join());
  lines.push([same(double, double), same(add, add), same(double, add), same(add, objects)].join());
  lines.push([objects.indexOf(add), objects.includes(double), same(through(add), add)].join());

  const value: unknown = objects[1];
  lines.push([typeof value, value === add, value === objects[1]].join());

  const maybe: object | undefined = objects.at(-9);
  const text: object | string = objects.length > 9 ? "text" : add;
  lines.push([typeof maybe, typeof text, text === add].join());

  const named: Named = { held: add };
  named.other = double;
  lines.push([typeof named.held, typeof named.other, named.held === add].join());

  const names = new WeakMap<object, string>();
  names.set(add, "add").set(double, "double").set(objects, "list");
  lines.push([names.get(add), names.get(double), names.get(objects), names.has(named)].join());
  const seen = new Set<object>([add, add, double]);
  lines.push([seen.size, seen.has(add), seen.has(named)].join());
  const weak = new WeakRef<object>(add);
  lines.push([weak.deref() === add, typeof weak.deref()].join());

  const call = objects[0];
  if (call === double) {
    lines.push("the same one");
  }
  lines.push([!!call, JSON.stringify({ held: call, list: [call] }), Object.keys(call ?? {}).length].join());

  const texts = [call, new Point(2), [1, [2]], through({ a: 1 })].map((one) => (one ?? {}).toString().slice(0, 8));
  lines.push(texts.join("|"));
  lines.push([valueOfA({ a: 5 }), valueOfA(add), valueOfA([1])].join());
  const keys = ["name", "call", "toString", "a", "0"];
  lines.push(keys.map((key) => [key in through(add), key in objects].join("/")).join());
  return lines.join("\n");
}
