type Value = string | number;

function size(items: Value[]): number {
  return items.length;
}

function text(items: readonly (Value | undefined)[]): string {
  let out = "";
  for (const item of items) out += `${typeof item} ${item};`;
  return out;
}

function add(items: Value[], value: Value): number {
  items.push(value);
  return items.length;
}

function swap(items: Value[]): void {
  const first = items[0]!;
  items[0] = items[1]!;
  items[1] = first;
}

function table(rows: Value[][]): string {
  let out = "";
  for (const row of rows) for (const cell of row) out += cell;
  return out;
}

function turn(rows: Value[][]): void {
  const last = rows[1]!;
  rows[1] = rows[0]!;
  rows[0] = last;
}

function chosen(isText: boolean): Value[] {
  return isText ? ["a"] : [1];
}

function maybe(items?: Value[]): string {
  return items === undefined ? "none" : `${items.length}${items[0]}`;
}

function anything(items: unknown[]): string {
  const first = items[0];
  items[0] = first;
  return typeof first;
}

function objects(items: object[]): number {
  items[0] = items[1]!;
  return items.length;
}

interface Box {
  items: Value[];
}

function called(use: (items: number[]) => number): number {
  return use([1, 2, 3]);
}

export function run(): string {
  const numbers = [1, 2];
  const wide: Value[] = numbers;
  let out = `${size(numbers)} ${text(numbers)} ${add(numbers, 3)} ${numbers.length} ${numbers[2]}`;
  swap(numbers);
  out += ` ${numbers[0]}${numbers[1]} ${wide[0]} ${wide[9]}`;
  wide[0] = 7;
  wide.length = 2;
  out += ` ${numbers[0]} ${numbers.length}`;
  const rows = [[1, 2], [3]];
  turn(rows);
  rows[0]![0] = 4;
  out += ` ${table(rows)} ${rows[1]!.length}`;
  const some = chosen(false);
  some[0] = 5;
  out += ` ${chosen(true)[0]} ${some[0]} ${maybe(numbers)} ${maybe()}`;
  out += ` ${anything(["b"])} ${anything(numbers)} ${objects(rows)} ${rows[0]![0]}`;
  const box: Box = { items: numbers };
  box.items[1] = 6;
  out += ` ${numbers[1]} ${called(size)} ${wide === numbers}`;
  const mixed: Value[] = [1];
  mixed.push("e");
  out += ` ${text(mixed)}`;
  return out;
}
