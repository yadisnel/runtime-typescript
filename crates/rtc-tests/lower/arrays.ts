// Arrays: a read outside them gives `undefined`, a write just after the end makes them grow.
function join(items: readonly number[]): string {
  let out = "";
  for (let i = 0; i < items.length; i++) {
    out += `${items[i]},`;
  }
  return out;
}

function total(first: number, ...rest: number[]): number {
  let sum = first;
  for (const item of rest) {
    sum += item;
  }
  return sum;
}

function pair(): [string, number] {
  return ["one", 1];
}

export function run(): string {
  const items = [1, 2, 3];
  const empty: string[] = [];
  items[1] = 20;
  items[3] = 4;
  const size = items.push(5, 6);
  let out = `${join(items)} ${size} ${items[-1]} ${items[1.5]} ${items[NaN]} ${items[99]} ${empty.length}`;
  const more = [0, ...items, 7];
  out += `;${join(more)} ${more === items} ${items === items}`;
  items[0]! += 5;
  items[2]!++;
  out += `;${join(items)}`;
  out += `;${total(1)} ${total(1, 2, 3)} ${total(1, ...items, 2)}`;
  const tuple = pair();
  tuple[1] = 2;
  out += `;${tuple[0]} ${tuple[1]} ${tuple.length}`;
  const table: (number | null)[][] = [[1, null], []];
  table[1]!.push(null, 3);
  out += `;${table[0]![1]} ${table[1]![1]} ${table[1]!.length} ${typeof table}`;
  const objects = [{ n: 1 }, { n: 2 }];
  objects[0]!.n = 8;
  out += `;${objects[0]!.n + objects[1]!.n}`;
  return out;
}
