// A value of no known type that `typeof` says is a function: nothing says how it is called, and it is compared and given
// on as any other.
interface Kept {
  held: unknown;
}

function one(): number {
  return 1;
}

function two(text: string): string {
  return text;
}

function compared(value: unknown): string {
  if (typeof value === "function") {
    return [value === one, two === value, value !== one, two !== value, value === value].join();
  }
  return "no function";
}

function ofObject(value: object): boolean {
  return typeof value === "function" && value === one;
}

function either(value: unknown): string {
  if (typeof value === "function" || typeof value === "string") {
    return `${value === one} ${value === "text"}`;
  }
  return "neither";
}

function given(value: unknown): unknown {
  return typeof value === "function" ? value : undefined;
}

function kept(value: unknown): Kept | undefined {
  if (typeof value !== "function") {
    return undefined;
  }
  return { held: value };
}

export function run(): string {
  const step = 2;
  const added = (x: number): number => x + step;
  const lines = [one, two, added, "text", 1, null, { a: 1 }].map(compared);
  lines.push([ofObject(one), ofObject(two), ofObject({ a: 1 })].join());
  lines.push([one, two, "text", "other", 1].map(either).join());
  lines.push([given(one) === one, given(added) === added, given(two) === one, given(1) === undefined].join());
  lines.push([kept(one)?.held === one, kept(added)?.held === two, kept(1) === undefined].join());
  return lines.join("\n");
}
