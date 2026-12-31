// `keyof` gives a key as its literal type: a number that names a property is not the text of it, and a member of an enum
// is itself.

enum Level {
  Low = 8,
  High = 5,
}
enum Color {
  Red = "red",
}

function keep<T extends object, K extends keyof T>(table: T, key: K): T[K] {
  return table[key];
}

const place = 3;
const table = { 0: "zero", "1": "one", name: "n", [place]: true, [Level.High]: 5, [Color.Red]: "r" };

keep(table, 0);
keep(table, "0");
keep(table, 1);
keep(table, "1");
keep(table, "name");
keep(table, 3);
keep(table, place);
keep(table, "3");
keep(table, Level.High);
keep(table, "5");
keep(table, Color.Red);
keep(table, "red");

interface Slots {
  0: string;
  1?: number;
  "2": boolean;
  [Level.Low]: string;
  3(): void;
}
const slot: keyof Slots = 1;
const text: keyof Slots = "1";
const quoted: keyof Slots = "2";
const number: keyof Slots = 2;
const method: keyof Slots = 3;

class Row {
  0 = "a";
  static 7 = 1;
  1(): number {
    return 1;
  }
  get 2(): string {
    return "b";
  }
}
const own: (keyof Row)[] = [0, 1, 2];
const wrong: (keyof Row)[] = ["0", "1", "2"];
const fixed: keyof typeof Row = 7;

type Copy<T> = { [P in keyof T]: T[P] };
type Names = { [P in 0 | "a"]: P };
const copied: keyof Copy<Slots> = "0";
const named: keyof Names = 0;
const unnamed: keyof Names = "0";
const picked: keyof Pick<Slots, 0 | "2"> = "0";
const omitted: keyof Omit<Slots, 0> = 1;
const left: keyof Omit<Slots, 0> = 0;
const partial: keyof Partial<Slots> = "1";
const recorded: keyof Record<0 | 1, string> = "1";
const spread = { ...table, more: 1 };
keep(spread, "0");
keep(spread, 0);

const names: Names = { 0: 0, a: "a" };
const same: { "0": string } = { 0: "x" };
const other: { 0: string } = { "0": "x" };
export const read: string = table[0] + table["0"] + same[0] + other["0"] + names.a;
export const all = [slot, text, quoted, number, method, own, wrong, fixed, copied, named, unnamed];
export const rest = [picked, omitted, left, partial, recorded];

function recordOf<K extends string | number, V>(given: Record<K, V>): K {
  throw new Error(`${typeof given}`);
}
function pickOf<K extends keyof Slots>(given: Pick<Slots, K>): K {
  throw new Error(`${typeof given}`);
}
function mappedOf<K extends string | number>(given: { [P in K]: P }): K {
  throw new Error(`${typeof given}`);
}
function sizes<T extends { 0: string; b: string }>(value: T): (keyof T)[] {
  value[0].concat(value.b);
  const one: keyof T = 0;
  const some: { key: keyof T }[] = [{ key: "b" }, { key: 0 }];
  return [one, 0, "b", "0", ...some.map((part) => part.key)];
}
const ofRecord: 0 | "b" = recordOf({ 0: true, b: false });
const notRecord: "0" = recordOf({ 0: true });
const ofPick: 0 | "2" = pickOf({ 0: "a", "2": true });
const ofMapped: 0 | "c" = mappedOf({ 0: 0, c: "c" });
mappedOf({ 0: "0" });
const partly: Partial<Record<0 | "d", string>> = { 0: "a" };
const whole: Record<"0", string> = { 0: "a" };
export const last = [ofRecord, notRecord, ofPick, ofMapped, partly, whole, sizes({ 0: "a", b: "b" })];
