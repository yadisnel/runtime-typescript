// Maps of numbers beside maps of unknown values: each one keeps its own values when entries leave it, also in the middle of
// a loop over it.
function fieldsOf(value: unknown): Map<string, unknown> {
  return typeof value === "object" && value !== null ? new Map(Object.entries(value)) : new Map();
}

function without<V>(values: Map<number, V>, left: number): string {
  for (let key = 0; key < values.size + key; key += 1) {
    if (key % left !== 0) {
      values.delete(key);
    }
    if (key > 200) {
      break;
    }
  }
  return [...values].map(([key, value]) => `${key}=${String(value)}`).join(" ");
}

export function run(): string {
  const lines: string[] = [];
  const fields = fieldsOf(JSON.parse('{"a": 1, "b": "x", "c": null}'));
  const counts = new Map<string, number>();
  for (const [name] of fields) {
    counts.set(name, (counts.get(name) ?? 0) + 1);
  }
  fields.delete("a");
  counts.delete("b");
  lines.push(`${[...counts].join(" ")} ${[...fields].join(" ")}`);
  const unknowns = new Map<number, unknown>();
  const numbers = new Map<number, number>();
  for (let key = 0; key < 100; key += 1) {
    unknowns.set(key, key % 2 === 0 ? key : `text ${key}`);
    numbers.set(key, key * 2);
  }
  lines.push(without(unknowns, 9), without(numbers, 25));
  const seen: string[] = [];
  for (const [key, value] of unknowns) {
    seen.push(`${key} ${String(value)}`);
    for (let other = key; other < key + 40; other += 1) {
      unknowns.delete(other);
    }
    if (key === 0) {
      unknowns.set(500, null);
    }
  }
  lines.push(seen.join(", "));
  unknowns.clear();
  unknowns.set(1, "again");
  numbers.clear();
  lines.push(`${unknowns.size} ${String(unknowns.get(1))} ${numbers.size}`);
  return lines.join("\n");
}
