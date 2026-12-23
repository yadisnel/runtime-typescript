// A template with a single value and `String(…)` give the string they are given, or the one `toString` returns: when the
// result outlives the call, so does that string.
const lines: string[] = [];
class Labelled {
  constructor(readonly n: number) {}
  toString(): string {
    return this.text(",");
  }
  text(by: string): string {
    return `${by}${this.n}`;
  }
}
export function run(): string {
  lines.length = 0;
  for (const n of [1, 2]) {
    const made = `a${n}`;
    lines.push(`${made}`);
    lines.push(String(made));
    const labelled = new Labelled(n);
    lines.push(`${labelled}`);
    lines.push(String(labelled));
    lines.push(labelled.toString());
  }
  return lines.join(" ");
}
