// The iterators of the typed arrays, and the typed arrays made from what an iterator gives (019 FR-013).
function nameOf(run: () => void): string {
  try {
    run();
    return "nothing";
  } catch (error) {
    return error instanceof Error ? error.name : "?";
  }
}

function total(values: Iterable<number>): number {
  let sum = 0;
  for (const value of values) sum += value;
  return sum;
}

/** The odd numbers below `limit`. */
class Odds implements Iterable<number> {
  private readonly limit: number;

  constructor(limit: number) {
    this.limit = limit;
  }

  [Symbol.iterator](): Iterator<number, undefined> {
    const limit = this.limit;
    let value = -1;
    return {
      next: (): IteratorResult<number, undefined> => {
        value += 2;
        return value < limit ? { done: false, value } : { done: true, value: undefined };
      },
    };
  }
}

function walks(out: string[]): void {
  const bytes = new Uint8Array([3, 1, 2]);
  for (const value of bytes) out.push(`value ${value}`);
  for (const [place, value] of bytes.entries()) out.push(`entry ${place} ${value}`);
  out.push([...bytes.keys()].join(), [...bytes.values()].join(), [...bytes].join());
  const [first, second = -1, ...rest] = bytes;
  out.push(`${first} ${second} ${rest.join()}`, String(total(bytes)), Array.from(bytes).join());
  out.push(Array.from(bytes, (value, place) => value * place).join(), String(Math.max(...bytes)));
  out.push(String(new Set(bytes).has(2)), String(new Map(bytes.entries()).get(1)));
  const bigs = new BigInt64Array([5n, -6n]);
  for (const value of bigs) out.push(`big ${value}`);
  out.push([...bigs.entries()].map(([place, value]) => `${place}:${value}`).join());
  out.push(bytes.values().map((value) => value + 1).toArray().join(), String([...new Float32Array(0)].length));
}

function steps(out: string[]): void {
  const values = new Int16Array([7]).values();
  out.push(String(values[Symbol.iterator]() === values), values[Symbol.toStringTag]);
  const one = values.next();
  out.push(`${one.done} ${one.value}`);
  const two = values.next();
  out.push(`${two.done} ${two.value}`, String(values.next().done));
}

function changes(out: string[]): void {
  const buffer = new ArrayBuffer(2, { maxByteLength: 8 });
  const grown = new Uint8Array(buffer);
  let seen = 0;
  for (const value of grown) {
    seen += 1;
    if (seen === 1) buffer.resize(4);
    grown[3] = 9;
    out.push(`grown ${value}`);
  }
  const values = grown.values();
  values.next();
  buffer.resize(1);
  out.push(String(values.next().done));
  buffer.resize(4);
  const fixed = new Uint8Array(buffer, 0, 4);
  const walk = fixed.keys();
  walk.next();
  buffer.resize(2);
  out.push(nameOf(() => walk.next()), nameOf(() => fixed.values()), nameOf(() => fixed.entries()));
  const lost = new Uint8Array(2);
  lost.buffer.transfer();
  out.push(nameOf(() => lost.keys()), nameOf(() => [...lost]));
}

function sources(out: string[]): void {
  out.push(new Uint8Array(new Set([1, 257, 3])).join(), new Float64Array(new Odds(8)).join());
  out.push(new Uint8Array(new Map([[1, 2]]).keys()).join(), new BigInt64Array(new Set([1n, 2n])).join());
  out.push(Uint8Array.from(new Set([4, 5])).join(), Int8Array.from(new Odds(6), (value) => -value).join());
  out.push(Uint16Array.from(["a", "bcd"], (text, place) => text.length * 10 + place).join());
  out.push(Uint16Array.from(new Set(["a", "bcd"]), (text) => text.length).join());
  out.push(new Int32Array(new Uint8Array([1, 2]).values()).join(), new Uint8Array([1, 2, 3].values()).join());
  const list = [1, 2, 3];
  const made = Uint8Array.from(list, (value) => {
    list[2] = 50;
    return value;
  });
  out.push(made.join(), list.join());
}

function like(source: ArrayLike<number>): string {
  return `${new Uint8Array(source).join()} ${Float64Array.from(source, (value) => value / 2).join()}`;
}

function lengths(out: string[]): void {
  out.push(Uint8Array.from({ length: 4 }, (_, place) => place * 3).join());
  out.push(new Uint8Array({ length: 2, 0: 5, 1: 6 }).join(), new Float32Array({ length: 2, 1: 7 }).join());
  out.push(Uint8Array.from({ length: 3, 0: 1, 2: 300 }).join(), Int16Array.from({ length: 0 }).join());
  out.push(BigInt64Array.from({ length: 2 }, (_, place) => BigInt(place)).join());
  out.push(nameOf(() => new BigInt64Array({ length: 1 })), new BigInt64Array({ length: 1, 0: 9n }).join());
  out.push(like(new Int8Array([4, 6])), like({ length: 1, 0: 8 }));
  out.push(Array.from({ length: 2, 0: "a", 1: "b" }, (text, place) => `${text}${place}`).join());
  out.push(Array.from({ length: 2 }, (_, place) => place).join());
}

function finds(out: string[]): void {
  const bytes = new Uint8Array([1, 2, 3]);
  const wipe = (value: number): boolean => {
    bytes.fill(0);
    return value > 0;
  };
  out.push(String(bytes.find(wipe)));
  bytes.set([1, 2, 3]);
  out.push(String(bytes.findLast(wipe)), String(bytes.find((value) => value > 9)));
  out.push(String(bytes.findLast((value) => value > 9)));
  const view: ArrayBufferView | number[] = bytes.length > 2 ? bytes : [];
  out.push(ArrayBuffer.isView(view) ? `view of ${view.byteLength}` : "a list");
}

export function run(): string {
  const out: string[] = [];
  walks(out);
  steps(out);
  changes(out);
  sources(out);
  lengths(out);
  finds(out);
  return out.join("\n");
}
