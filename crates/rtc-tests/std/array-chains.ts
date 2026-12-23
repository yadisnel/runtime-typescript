interface Order {
  id: number;
  paid: boolean;
  total: number;
  note?: string;
}

class Priced {
  constructor(readonly total: number) {}
  get double(): number {
    return this.total * 2;
  }
}

function orders(): Order[] {
  return [
    { id: 1, paid: true, total: 10 },
    { id: 2, paid: false, total: 20, note: "late" },
    { id: 3, paid: true, total: 30, note: "gift" },
    { id: 4, paid: true, total: 0 },
  ];
}

function half(value: number): number {
  if (value === 3) {
    throw new RangeError("three");
  }
  return value / 2;
}

export function run(): string {
  const out: string[] = [];
  const all = orders();
  out.push(all.filter((o) => o.paid).map((o) => o.total).join());
  out.push(all.map((o) => o.total).filter((n) => n > 5).map((n) => `${n}!`).join());
  // The position is the one in the array that the function would get.
  out.push(all.filter((o) => o.paid).map((o, i) => `${i}:${o.id}`).join());
  out.push(all.filter((o, i) => i % 2 === 0).filter((o, i) => i > 0).map((o, i) => o.id * 10 + i).join());
  out.push(all.map((o) => o.note).filter((note) => note).join("|"));
  out.push(all.map((o) => o.note).filter((note) => note !== undefined).map((note) => note.length).join());
  out.push(all.map((o) => ({ key: o.id, text: `#${o.id}` })).filter((o) => o.key !== 2).map((o) => o.text).join());
  let least = 15;
  out.push(all.filter((o) => o.total > least).map((o) => o.total - least).join());
  least = 5;
  out.push(all.filter((o) => o.total > least).map((o) => o.total - least).join());
  out.push([[1, 2], [3], []].filter((list) => list.length > 0).map((list) => list.length).join());
  out.push(["b", "a", "c"].filter((s) => s !== "a").map((s) => s + s).sort().join());
  out.push([3n, 4n].map((n) => n * 2n).filter((n) => n > 6n).map((n) => `${n}`).join());
  out.push([new Priced(1), new Priced(2)].map((p) => p.double).filter((n) => n > 2).join());
  const none: number[] = [];
  out.push(`${none.map((n) => n + 1).filter((n) => n > 0).length}`);
  const made = [1, 2, 3].map((n) => n * n).filter((n) => n !== 4);
  made.push(16);
  out.push(made.join());
  // What the functions do is seen in the order of JavaScript.
  const seen: string[] = [];
  const kept = [1, 2, 3]
    .map((n) => {
      seen.push(`m${n}`);
      return n;
    })
    .filter((n) => {
      seen.push(`f${n}`);
      return n > 1;
    });
  out.push(`${kept.join()} ${seen.join()}`);
  try {
    out.push([2, 4, 3].map((n) => half(n)).filter((n) => n > 1).join());
  } catch (error) {
    out.push(`${error}`);
  }
  const grown = [1, 2, 3];
  const twice = grown.map((n) => {
    if (n < 3) {
      grown.push(n);
    }
    return n * 2;
  }).filter((n) => n > 2);
  out.push(`${twice.join()} ${grown.join()}`);
  return out.join("\n");
}
