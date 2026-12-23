// Variables of type `number` that hold nothing but whole numbers, held as integers, among others that do not.
function sum(values: number[]): number {
  let total = 0;
  for (let i = 0; i < values.length; i++) {
    total += values[i] ?? 0;
  }
  return total;
}

function backwards(text: string): string {
  let out = "";
  for (let i = text.length - 1; i >= 0; i -= 1) {
    out += text[i] ?? "";
  }
  return out;
}

function steps(n: number): string {
  let v = n | 0;
  const before = v++;
  const after = ++v;
  v -= 5;
  v *= -3;
  const half = v / 2;
  const least = v === 6 ? "six" : "other";
  return `${before} ${after} ${v} ${half} ${least} ${v > 5.5} ${v < NaN}`;
}

function captured(values: string[]): string {
  const last = values.length - 1;
  const read = (): string => `${values[last]} ${last}`;
  const pair: { at: number; or: number | string } = { at: last, or: last };
  return `${read()} ${pair.at} ${pair.or}`;
}

function outside(values: number[]): string {
  const at = values.length;
  const under = -1;
  const written = [...values];
  for (let i = 0; i < 3; i++) {
    written[i] = (written[i] ?? 0) * 10;
  }
  return `${values[at]} ${values[under]} ${written.join()}`;
}

function search(rows: number[][], wanted: number): string {
  let tries = 0;
  outer: for (let row = 0; row < rows.length; row++) {
    const cells = rows[row] ?? [];
    for (let cell = 0; cell < cells.length; cell++) {
      tries = row * 10 + cell;
      if (cells[cell] === wanted) {
        break outer;
      }
    }
  }
  return `${tries} ${1 / (0 * tries) > 0}`;
}

async function waits(values: number[]): Promise<number> {
  let total = 0;
  for (let i = 0; i < values.length; i++) {
    total += await Promise.resolve((values[i] ?? 0) + i);
  }
  return total;
}

export async function run(): Promise<string> {
  const lines = [String(sum([1, 2.5, 3])), backwards("abc"), steps(4.7), captured(["x", "y"]), outside([1, 2, 3])];
  lines.push(search([[1, 2], [3, 4]], 4), String(await waits([5, 6])));
  return lines.join(" | ");
}
