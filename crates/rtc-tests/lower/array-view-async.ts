// Node keeps the text: an array of numbers has no room for it (JD-035).
async function put(items: (string | number)[], value: string | number): Promise<string> {
  await undefined;
  items.push(value);
  return `${items.length}`;
}

async function all(items: (string | number)[]): Promise<string> {
  let out = await put(items, 1);
  try {
    out += await put(items, "x");
  } catch {
    out += " caught";
  }
  try {
    items.push("y");
    out += " kept";
  } catch {
    out += " caught";
  }
  return out;
}

export async function run(): Promise<string> {
  const numbers = [1];
  const rows = [[1], [2]];
  return `${await all([1])}, ${await all(numbers)}, ${again(rows)} ${rows[2]![0]}`;
}

function again(items: Iterable<string | number>[]): number {
  items.push(items[0]!);
  return items.length;
}
