type Value = string | number;

function joined(items: Value[]): string {
  return items.map((item) => `${typeof item}:${item}`).join(",");
}

function reversed(items: Value[]): Value[] {
  return items.reverse();
}

function sorted(items: Value[]): Value[] {
  return items.sort((a, b) => (`${a}` < `${b}` ? -1 : 1));
}

function found(items: readonly Value[], value: Value): string {
  return `${items.indexOf(value)} ${items.includes(value)}`;
}

export function run(): string {
  const parts = "c,a,b".split(",");
  const numbers = [3, 1, 2];
  let out = `${joined(parts)} ${joined(numbers)} ${reversed(parts) === parts} ${parts.join("")}`;
  sorted(parts);
  sorted(numbers);
  out += ` ${parts.join("")} ${numbers.join("")} ${found(parts, "b")} ${found(numbers, 9)} ${found(numbers, 3)}`;
  const wide: Value[] = parts;
  wide.splice(1, 1);
  out += ` ${parts.length} ${wide} ${[...wide, 4].length} ${wide.concat([5]).join("")}`;
  const keys: (string | undefined)[] = Object.keys({ x: 1, y: 2 });
  out += ` ${keys.length} ${keys[1]} ${keys}`;
  return out;
}
