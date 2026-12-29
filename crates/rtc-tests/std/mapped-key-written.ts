// The keys of a mapped type keep the order of their union through type parameters, conditional types, templates and
// the elements of a tuple (JD-011).

type Many = "third" | "first" | "second";
type Flags<K extends string> = Record<K, boolean>;
type Few = Record<Exclude<Many, "first">, number>;
type Longer<T> = T extends "second" ? never : T;
type Loud = Record<Uppercase<Many>, number>;
type Paths = { [K in `/${Many}`]: number };

const STEPS = ["start", "middle", "end"] as const;
type Step = (typeof STEPS)[number];

interface Source {
  yes: number;
  no: number;
  maybe: number;
}

type Copied = { [K in keyof Source]: string };

interface Holder<K extends string> {
  held: Record<K, number>;
}

export function run(): string {
  const flags: Flags<Many> = { third: true, first: false, second: true };
  const few: Few = { third: 1, second: 2 };
  const longer: Record<Longer<Many>, string> = { third: "t", first: "f" };
  const loud: Loud = { THIRD: 3, FIRST: 1, SECOND: 2 };
  const paths: Paths = { "/third": 3, "/first": 1, "/second": 2 };
  const steps: Record<Step, number> = { start: 1, middle: 2, end: 3 };
  const copied: Copied = { yes: "y", no: "n", maybe: "m" };
  const holder: Holder<"right" | "left"> = { held: { right: 1, left: 2 } };
  return [
    JSON.stringify(flags),
    JSON.stringify(few),
    JSON.stringify(longer),
    JSON.stringify(loud),
    JSON.stringify(paths),
    JSON.stringify(steps),
    JSON.stringify(copied),
    JSON.stringify(holder),
  ].join("\n");
}
