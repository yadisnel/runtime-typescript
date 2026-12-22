// `Set` keeps each value once, in the order in which they were added (019 FR-005).
const lines: string[] = [];

function note(...values: (string | number | boolean | undefined)[]): void {
  lines.push(values.map((value) => `${value}`).join(" "));
}

const seen = new Set<string>();
seen.add("a").add("b").add("a");
note(seen.size, seen.has("a"), seen.has("c"));
note(seen.delete("a"), seen.delete("a"), seen.size);
seen.add("a");
for (const value of seen) {
  note(value);
}
for (const [one, other] of seen.entries()) {
  note(one, other);
}
seen.forEach((value, same, set) => note(value === same, set.size));

const numbers = new Set([3, 1, 3, 2, 1, -0, 0, NaN, NaN]);
note(numbers.size, numbers.has(0), numbers.has(NaN));
let text = "";
for (const value of numbers.values()) {
  text += `${value};`;
}
note(text);
const letters = new Set("hello");
note(letters.size, letters instanceof Set, letters[Symbol.toStringTag]);
letters.clear();
note(letters.size, letters.has("h"));

// Values added on the way are visited too, and one removed and added again is visited again.
const queue = new Set([1]);
let visits = 0;
for (const value of queue) {
  visits += 1;
  queue.delete(value);
  if (value < 100) {
    queue.add(value + 1);
  }
}
note(visits, queue.size);

const objects = new Set<object>();
const one = { id: 1 };
objects.add(one).add({ id: 1 }).add([1]);
note(objects.size, objects.has(one), objects.has({ id: 1 }));

export function run(): string {
  return lines.join("\n");
}
