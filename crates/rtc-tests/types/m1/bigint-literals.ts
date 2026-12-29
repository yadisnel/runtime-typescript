// Literal types of `bigint`: each value is a type of its own, whatever base it is written in.
const same: 16n = 0x10n;
const other: 1n = 2n;
const minus: -1n = -1n;
const sign: -1n = 1n;
const separated: 1000n = 1_000n;
const zero: 0n = -0n;
const wide: bigint = 1n;
const narrow: 1n = wide;
const number: 1 = 1n;
const literal: 1n = 1;

const fixed = 1n;
const fixedShown: null = fixed;
let open = 1n;
const openShown: null = open;
open = 2n;
const negative = -5n;
const negativeShown: null = negative;
const kept = { size: 1n } as const;
const keptShown: null = kept;
const loose = { size: 1n };
const looseShown: null = loose;
const listed = [1n, 2n] as const;
const listedShown: null = listed;
const list = [1n, 2n];
const listShown: null = list;

type Size = 1n | 2n | 3;
function rest(x: Size): number {
  if (x === 1n) return 1;
  switch (x) {
    case 2n:
      return 2;
    default: {
      const left: 3 = x;
      return left;
    }
  }
}
function cases(x: Size): number {
  switch (x) {
    case 5n:
      return 5;
    case 1n:
      return 1;
  }
  const left: null = x;
  void left;
  return 0;
}
function apart(x: Size): boolean {
  return x === 4n;
}
function truth(x: 0n | 1n | -1n): void {
  if (x) {
    const set: null = x;
    void set;
  } else {
    const unset: null = x;
    void unset;
  }
}
function kinds(x: 1n | 2n | "a" | 3): void {
  if (typeof x === "bigint") {
    const big: null = x;
    void big;
  } else {
    const small: null = x;
    void small;
  }
}
function wideTruth(x: bigint): void {
  if (x === 7n) {
    const seven: null = x;
    void seven;
  }
  if (!x) {
    const none: null = x;
    void none;
  }
}

type Text = `${1n | -2n}px`;
const text: Text = "1px";
const wrongText: Text = "3px";
type Parsed<T> = T extends `${infer N extends bigint}n` ? N : never;
const parsed: Parsed<"12n"> = 12n;
const wrongParsed: Parsed<"12n"> = 13n;

declare function identity<T>(value: T): T;
declare function bounded<T extends bigint>(value: T): T;
declare function exact<const T>(value: T): T;
const inferred: null = identity(1n);
let changed = identity(1n);
const changedShown: null = changed;
const boundedShown: null = bounded(3n);
const exactShown: null = exact([1n]);

type Extends = 1n extends bigint ? "yes" : "no";
const extended: Extends = "no";
type Both = 1n & 2n;
const both: Both = 1n;
type Within = 1n & bigint;
const within: Within = 2n;
type Joined = 1n | bigint;
const joined: null = null as unknown as Joined;
type Left = Exclude<1n | 2n, 1n>;
const left: Left = 1n;

interface Small {
  kind: 1n;
  small: string;
}
interface Large {
  kind: 2n;
  large: string;
}
function told(value: Small | Large): string {
  if (value.kind === 1n) return value.small;
  return value.small;
}

class Held {
  readonly fixed = 1n;
  free = 1n;
}
const heldFixed: null = new Held().fixed;
const heldFree: null = new Held().free;
const asserted = "a" as 1n;
const satisfied = 2n satisfies 1n;

void [same, other, minus, sign, separated, zero, narrow, number, literal, fixedShown, openShown, negativeShown];
void [keptShown, looseShown, listedShown, listShown, rest, cases, apart, truth, kinds, wideTruth, text, wrongText];
void [parsed, wrongParsed, inferred, changedShown, boundedShown, exactShown, extended, both, within, joined, left];
void [told, heldFixed, heldFree, asserted, satisfied];
