// A `for…of` over a collection sees what the iterator of ECMAScript sees: the entries that are added and removed on the
// way, and the iterator that a subclass writes (009 FR-007).
const lines: string[] = [];

const ages = new Map([["ann", 1], ["bob", 2], ["cid", 3]]);
for (const [name, age] of ages) {
  if (age === 1) {
    ages.delete("bob");
    ages.set("dan", 4);
    ages.delete("ann");
    ages.set("ann", 5);
  }
  if (age === 4) continue;
  lines.push(`${name}=${age}`);
}

const seen = new Set([1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
const order: number[] = [];
for (const value of seen) {
  order.push(value);
  for (let gone = value + 1; gone <= value + 7 && value < 3; gone += 1) seen.delete(gone);
  if (value === 9) seen.add(2);
  if (value === 2) break;
}
lines.push(order.join(" "), [...seen].join(" "), `${Math.max(...seen)}`);

const cleared = new Set(["a", "b"]);
for (const value of cleared) {
  lines.push(value);
  if (value === "a") {
    cleared.clear();
    cleared.add("z");
  }
}

class Twice extends Set<number> {
  override *[Symbol.iterator](): SetIterator<number> {
    for (const value of super.values()) {
      yield value;
      yield value * 10;
    }
  }
}
class Plain extends Set<number> {}
function total(values: Set<number>): number {
  let sum = 0;
  for (const value of values) sum += value;
  return sum;
}
lines.push(`${total(new Twice([1, 2]))} ${total(new Plain([1, 2]))} ${total(new Set([5]))}`);

function shown(values: Set<string> | Map<string, number>): string {
  let text = "";
  for (const value of values) text += typeof value === "string" ? value : value[0] + ":" + value[1];
  return text;
}
lines.push(shown(new Set(["x", "y"])), shown(new Map([["k", 1]])));

const later: (() => number)[] = [];
for (const value of new Uint8Array([3, 4])) later.push(() => value);
lines.push(later.map((one) => one()).join(" "));
for (const value of new Float64Array(0)) lines.push(`${value}`);
for (const one of new Set([1, 2])) {
  for (const other of new Set([one, 9])) {
    if (other === 9) continue;
    lines.push(`${one}${other}`);
  }
}
try {
  for (const value of new Set([1])) throw new Error(`at ${value}`);
} catch (error) {
  lines.push(error instanceof Error ? error.message : "");
}

export function run(): string {
  return lines.join("\n");
}
