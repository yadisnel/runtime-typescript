// A `let` that begins as `null` or `undefined` holds what it is assigned.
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

console.log(last(["a", "b"]), last([]));
console.log(longest([{ name: "x", size: 1 }, { name: "y", size: 3 }, { name: "z", size: 2 }]), longest([]));

let value = null;
console.log(value);
value = 1;
console.log(value + 1);
value = "text";
console.log(value.length);
value = null;
console.log(value);
