// The spread of a value that may be no object copies nothing where it is none.

interface Options {
  name?: string;
  size?: number;
}

const known: Options[] = [{ name: "a", size: 1 }];

function joined(place: number, more: Options | null): Options {
  return { size: 7, ...known[place], ...more };
}

function flagged(isLong: boolean): { id: number; note?: string } {
  return { id: 1, ...(isLong && { note: "long" }) };
}

function shown(options: Options): string {
  return `${options.name ?? "-"} ${options.size ?? "-"}`;
}

export function run(): string {
  const lines = [joined(0, null), joined(1, null), joined(1, { name: "c" }), joined(0, { size: 3 })].map(shown);
  lines.push(flagged(true).note ?? "-", flagged(false).note ?? "-");
  return lines.join("\n");
}
