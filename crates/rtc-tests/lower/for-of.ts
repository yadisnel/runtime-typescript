// `for…of` over an array is an index loop that reads the length again at each step.
function growing(): string {
  const items = [1, 2, 3];
  let out = "";
  for (const item of items) {
    if (item < 3) {
      items.push(item * 10);
    }
    out += `${item} `;
  }
  return out;
}

export function run(): string {
  let out = growing();
  const readers: (() => number)[] = [];
  for (const n of [1, 2, 3]) {
    readers.push(() => n);
  }
  for (const read of readers) {
    out += read();
  }
  outer: for (const row of [[1, 2], [3, 4], [5, 6]]) {
    for (const cell of row) {
      if (cell === 2) {
        continue outer;
      }
      if (cell === 5) {
        break outer;
      }
      out += `;${cell}`;
    }
  }
  let last = 0;
  for (last of [7, 8]) {
    out += `;${last}`;
  }
  const sizes: { name: string; size?: number }[] = [{ name: "a", size: 4 }, { name: "b" }];
  for (const { name, size = 1 } of sizes) {
    out += `;${name}${size}`;
  }
  const entries: [string, number][] = [["k", 1], ["l", 2]];
  for (let [key, value] of entries) {
    value += 1;
    out += `;${key}${value}`;
  }
  return `${out};${last}`;
}
