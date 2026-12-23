// An array or a tuple where an object type takes it: it is the same object, and `length` is the one of the list.
interface Sized {
  length: number;
}

interface Named {
  readonly length: number;
  label?: string;
}

function size(value: Sized): number {
  return value.length;
}

function sizeOf({ length }: Sized): number {
  return length;
}

function named(value: Named): string {
  return `${value.length}${value.label ?? "-"}`;
}

function either(value: Sized | string): string {
  return typeof value === "string" ? value : `${value.length}`;
}

function kind(value: object): string {
  return `${typeof value}${Array.isArray(value)}`;
}

function keep<T extends object>(value: T): T {
  return value;
}

class Box {
  constructor(public held: object, public length: number) {}
}

function grown(items: number[]): string {
  const seen: Sized = items;
  const before = seen.length;
  items.push(1);
  return `${before}${seen.length}`;
}

export function run(): string {
  const list: object = [1, 2];
  const same = list;
  const pair: [number, string] = [1, "a"];
  const names = ["a", "b", "c"];
  const box = new Box(names, 7);
  const all: object[] = [names, pair, box, { a: 1 }];
  const maybe: Sized | undefined = names.length > 2 ? names : undefined;
  let out = `${kind(list)} ${kind(pair)} ${kind(box)} ${list === same} ${box.held === names}`;
  out += ` ${size([1, 2, 3])} ${size(pair)} ${size(names)} ${size(box)} ${size({ length: 9 })}`;
  out += ` ${sizeOf(names)} ${sizeOf(box)} ${named(names)} ${named({ length: 1, label: "l" })}`;
  out += ` ${either(names)} ${either("text")} ${either(box)} ${keep(names)[1]} ${all.length} ${all.indexOf(pair)}`;
  out += ` ${maybe?.length} ${grown([])}`;
  return out;
}
