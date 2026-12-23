// An index of a mapped type whose keys wait for a type parameter must be one of those keys (007 T006).

type Codes = { first: "x"; second: "y" };
type Same<K extends "x" | "y"> = { [P in K]: P }[K];
type Through<K extends keyof Codes> = { [P in Codes[K]]: P }[Codes[K]];
type Other<K extends "x" | "y", L extends "x" | "y"> = { [P in K]: P }[L];
type Fixed<K extends keyof Codes> = { [P in Codes[K]]: P }["x"];
type Renamed<K extends "x" | "y"> = { [P in K as `get_${P}`]: P }[K];
type KeysOf<T, L extends "x"> = { [P in keyof T]: P }[L];

const same: Same<"x"> = "x";
const through: Through<"second"> = "y";
void [same, through];
export type All = [Other<"x", "x">, Fixed<"first">, Renamed<"x">, KeysOf<{ x: 1 }, "x">];
