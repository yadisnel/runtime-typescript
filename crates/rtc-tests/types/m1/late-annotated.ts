// @filename: main.ts
export function early(): number {
  return text;
}
export function earlyNull(): number {
  return held;
}
export function earlyUndefined(): number {
  return missing;
}
export class Reader {
  read(): string | null {
    const now = held;
    held = this.name;
    return now;
  }
  name = "n";
}
let text: string | undefined;
let held: string | null = null;
let missing: string | undefined = undefined;
text = "a";
missing = "a";
held = 1;
