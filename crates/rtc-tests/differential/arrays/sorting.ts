// Sorting is stable, puts `undefined` at the end and calls the function only with values.

interface Row {
  readonly key: number;
  readonly at: number;
}

function rows(count: number, keys: number): Row[] {
  let seed = 7;
  return Array.from({ length: count }, (_, at) => {
    seed = (seed * 1103515245 + 12345) % 2147483648;
    return { key: seed % keys, at };
  });
}

export function run(): string {
  const lines: string[] = [];
  for (const [count, keys] of [[0, 1], [1, 1], [2, 2], [11, 3], [100, 7], [1000, 10], [513, 1]] as const) {
    const sorted = rows(count, keys).sort((a, b) => a.key - b.key);
    const isStable = sorted.every((row, at) => {
      const before = sorted[at - 1];
      return before === undefined || before.key < row.key || (before.key === row.key && before.at < row.at);
    });
    lines.push(`${count} ${isStable} ${sorted.slice(0, 5).map((row) => `${row.key}:${row.at}`).join()}`);
  }
  const holes: (number | undefined)[] = [3, undefined, 1, undefined, 2];
  let calls = 0;
  holes.sort((a, b) => {
    calls += a === undefined || b === undefined ? 1 : 0;
    return Number(b) - Number(a);
  });
  lines.push(`${holes.map(String).join()} ${calls}`);
  lines.push([10, 9, 1, -1, -2, 100, 0].sort().join(), [true, false, true].sort().join(), ["b", "", "a"].toSorted().join("|"));
  const kept = [3, 1, 2];
  const other = kept.toSorted((a, b) => b - a);
  lines.push(`${kept.join()} ${other.join()} ${kept.toReversed().join()} ${kept.with(-1, 9).join()} ${kept.toSpliced(1, 1, 7, 8).join()}`);
  try {
    [2, 1].sort(() => {
      throw new RangeError("stop");
    });
  } catch (error) {
    lines.push(error instanceof RangeError ? error.message : "another error");
  }
  return lines.join("\n");
}

console.log(run());
