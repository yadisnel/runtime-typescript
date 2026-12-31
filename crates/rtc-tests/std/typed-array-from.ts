// `from` without a function converts each element, as a write in the array does.

const lines: string[] = [];

function kind(run: () => unknown): string {
  try {
    run();
    return "nothing";
  } catch (error) {
    return error instanceof Error ? error.name : "other";
  }
}

class Price {
  constructor(readonly cents: number) {}

  valueOf(): number {
    return this.cents;
  }
}

function numbers(): void {
  lines.push(Int32Array.from(["1", "20", "x"]).join());
  lines.push(Float64Array.from([true, "2.5", 3, null, undefined]).join());
  lines.push(Uint8Array.from(new Set(["3", "4"])).join());
  lines.push(Int16Array.from([new Price(250), new Price(-1)]).join());
  lines.push(Float32Array.from({ length: 3, 0: "7", 1: "8" }).join());
  lines.push(Int8Array.from([1, 2], (value) => value * 2).join());
  lines.push(kind(() => Int32Array.from([1n])), kind(() => Int32Array.from([Symbol.iterator])));
}

function bigints(): void {
  lines.push(BigInt64Array.from(["5", 6n, true]).join());
  lines.push(BigUint64Array.from([{ valueOf: () => 9n }]).join());
  lines.push(kind(() => BigInt64Array.from([5])), kind(() => BigInt64Array.from([null])));
  lines.push(kind(() => BigInt64Array.from(["x"])), kind(() => BigInt64Array.from({ length: 1 })));
}

/** A conversion that empties the list it comes from. */
function emptied(): void {
  const values = [
    0,
    {
      valueOf(): number {
        values.length = 0;
        return 100;
      },
    },
    2,
  ];
  lines.push(`${Int32Array.from(values).join()} ${values.length}`);
}

export function run(): string {
  lines.length = 0;
  numbers();
  bigints();
  emptied();
  return lines.join("\n");
}
