// A `let` that begins as `null` or `undefined` holds what it is assigned.
const lines: string[] = [];

function note(...values: (string | number | null | undefined)[]): void {
  lines.push(values.map((value) => `${value}`).join(" "));
}

function last(items: string[]): string {
  let found = null;
  for (const item of items) {
    found = item;
  }
  return found === null ? "none" : found.toUpperCase();
}

function longest(rows: { name: string; size: number }[]): string {
  let best = undefined;
  for (const row of rows) {
    if (best === undefined || row.size > best.size) {
      best = row;
    }
  }
  return best?.name ?? "empty";
}

note(last(["a", "b"]), last([]));
note(longest([{ name: "x", size: 1 }, { name: "y", size: 3 }, { name: "z", size: 2 }]), longest([]));

let value = null;
note(value);
value = 1;
note(value + 1);
value = "text";
note(value.length);
value = null;
note(value);

export function run(): string {
  return lines.join("\n");
}

console.log(run());
