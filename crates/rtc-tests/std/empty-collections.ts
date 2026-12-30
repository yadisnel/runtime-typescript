// A `Set` made without a value that tells its elements holds values of type `unknown`.
const lines: string[] = [];

const seen = new Set();
const point = { x: 1 };
seen.add(1).add("one").add(point).add(undefined).add(1);
lines.push(`${seen.size} ${seen.has(1)} ${seen.has("1")} ${seen.has(point)} ${seen.has({ x: 1 })}`);
for (const value of seen) {
  lines.push(typeof value === "string" ? value.toUpperCase() : typeof value);
}
seen.delete("one");
lines.push(`${seen.size}`);

const none = new Set(null);
lines.push(`${none.size} ${[...none].length}`);

const given: Set<number> = new Set();
given.add(2).add(3);
let sum = 0;
for (const value of given) {
  sum += value;
}
lines.push(`${sum}`);

const weak = new WeakSet();
weak.add(point);
lines.push(`${weak.has(point)} ${weak.has({})}`);

const list = new Array();
list.push(1, "two");
lines.push(`${list.length} ${typeof list[1]}`);

export async function run(): Promise<string> {
  const waited = await new Promise((resolve) => resolve("done"));
  lines.push(typeof waited === "string" ? waited : "other");
  return lines.join("\n");
}
