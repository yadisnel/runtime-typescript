// A computed key names a member through its literal type: one name, or the ones of a union, told apart when it runs.
const key = "size";
type Side = "left" | "right";
type Row = 0 | 1;

class Named {
  [key] = 4;
  ["run"](): string {
    return "ran";
  }
  static ["made"] = 1;
  static zero(): string {
    return "z";
  }
  static one(): string {
    return "o";
  }
}

function read(sides: Record<Side, number>, side: Side): number {
  return sides[side];
}

function change(sides: { left: number; right: number }, side: Side): number {
  sides[side] = 5;
  sides[side] += 2;
  return sides[side]++;
}

function side(log: string[], name: Side): Side {
  log.push(name);
  return name;
}

function apply(pair: { left: (n: number) => number; right: (n: number) => number }, name: Side): number {
  return pair[name](10);
}

function method(name: "zero" | "one"): string {
  return Named[name]();
}

function mixed(value: { id: number; label: string }, name: "id" | "label"): string {
  const { [name]: part } = value;
  return `${typeof part} ${part} ${value[name]}`;
}

function cell(pair: [string, number], row: Row): string | number {
  return pair[row];
}

export function run(): string {
  const box = { [key]: 3, ["name"]: "b" };
  const { [key]: size, ["name"]: name = "none" } = box;
  const sides = { left: 1, right: 2 };
  const log: string[] = [];
  let out = `${box.size}${box[key]}${box["name"]} ${size}${name}`;
  out += `;${read(sides, "right")} ${change(sides, "left")} ${sides.left} ${sides[side(log, "right")]} ${log.length}`;
  out += `;${apply({ left: (n) => n + 1, right: (n) => n * 2 }, "right")} ${method("one")}${method("zero")}`;
  const named = new Named();
  out += `;${named.size}${named[key]}${named.run()}${named["run"]()}${Named["made"]}`;
  out += `;${mixed({ id: 7, label: "x" }, "id")},${mixed({ id: 7, label: "x" }, "label")}`;
  out += `;${cell(["a", 1], 0)}${cell(["a", 1], 1)}`;
  const table = { 0: "zero", 1: "one" };
  const row: Row = log.length > 5 ? 0 : 1;
  out += `;${table[row]} ${table[0]}`;
  return out;
}
