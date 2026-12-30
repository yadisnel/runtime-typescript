// Two objects with the same fields written in another order keep each its own order.

interface Forward {
  beta: number;
  alpha: number;
}

interface Backward {
  alpha: number;
  beta: number;
}

function shown(of: object): string {
  return `${Object.keys(of).join()} ${JSON.stringify(of)}`;
}

function literals(): string[] {
  const one = { b: 1, a: 2 };
  const other = { a: 1, b: 2 };
  return [
    `${Object.keys(one).join()} ${JSON.stringify(one)} ${JSON.stringify({ ...one, c: 3 })}`,
    `${Object.keys(other).join()} ${JSON.stringify(other)} ${JSON.stringify({ ...other, c: 3 })}`,
    JSON.stringify([one, other]),
    `${shown(one)} ${shown(other)}`,
  ];
}

function interfaces(): string[] {
  const one: Forward = { beta: 1, alpha: 2 };
  const other: Backward = { alpha: 1, beta: 2 };
  return [
    `${Object.keys(one).join()} ${JSON.stringify(one)} ${JSON.stringify({ ...one, more: 3 })}`,
    `${Object.keys(other).join()} ${JSON.stringify(other)} ${JSON.stringify({ ...other, more: 3 })}`,
  ];
}

function records(): string[] {
  const one: Record<"zeta" | "eta", number> = { zeta: 1, eta: 2 };
  const other: Record<"eta" | "zeta", number> = { eta: 1, zeta: 2 };
  return [
    `${Object.keys(one).join()} ${JSON.stringify(one)} ${JSON.stringify({ ...one, more: 3 })}`,
    `${Object.keys(other).join()} ${JSON.stringify(other)} ${JSON.stringify({ ...other, more: 3 })}`,
  ];
}

interface Options {
  host: string;
  port?: number;
  path?: string;
  secure: boolean;
}

function wanted(options: Options): string {
  return `${options.host}:${options.port ?? 0}${options.path ?? "/"} ${options.secure} ${JSON.stringify(options)}`;
}

/** Literals of one type that write other properties, or the same ones in another order. */
function against(): string[] {
  const all: Options[] = [
    { host: "a", secure: true },
    { secure: false, host: "b" },
    { path: "/c", host: "c", secure: true, port: 1 },
  ];
  return all.map(wanted);
}

const FIRST = { low: 1, high: 2 };
const LAST = { high: 1, low: 2 } as const;

/** What a spread copies enters where the spread is, and a key keeps the place it first had. */
function spreads(some: { low?: number; high: number }): string[] {
  const nested = { ...LAST, at: { ...FIRST, ...LAST } };
  return [
    JSON.stringify({ ...LAST, low: 3 }),
    JSON.stringify({ low: 3, ...some }),
    JSON.stringify({ mid: 0, ...FIRST, high: 5 }),
    JSON.stringify(nested),
    Object.entries({ ...nested, at: 1 }).join(" "),
    Object.values(LAST).join(),
  ];
}

export function run(): string {
  return [...literals(), ...interfaces(), ...records(), ...against(), ...spreads({ high: 1, low: 2 })].join("\n");
}
