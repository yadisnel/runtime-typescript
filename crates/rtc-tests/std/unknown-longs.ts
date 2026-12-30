// @environment: the integers of 64 bits in a value whose type is not known.
import { i64, u64 } from "rt:num";
import { is } from "rt:validate";

interface Row {
  id: i64;
  mark: u64;
  name: string;
}

const LAST_EXACT: i64 = 9007199254740992;
const LONG: i64 = 9007199254740993;
const LEAST: i64 = -9223372036854775808;
const MOST: i64 = 9223372036854775807;
const PAST: u64 = 9223372036854775808;
const GREATEST: u64 = 18446744073709551615;

function held(value: unknown): unknown {
  return value;
}

/** What each integer is as a text, as JSON and to `typeof`. */
function texts(): string[] {
  const all = [
    held(LAST_EXACT),
    held(-LAST_EXACT),
    held(LONG),
    held(-LONG),
    held(LEAST),
    held(MOST),
    held(PAST),
    held(GREATEST),
    held(u64(LONG)),
  ];
  return all.map((one) => `${String(one)} ${JSON.stringify(one)} ${typeof one}`);
}

/** The integers are equal by their value, whatever type they had. */
function equalities(): string {
  const pairs: [unknown, unknown][] = [
    [held(LONG), held(u64(LONG))],
    [held(LONG), held(LONG - 1)],
    [held(MOST), held(PAST)],
    [held(5), held(i64(5))],
    [held(1152921504606846976), held(i64(1152921504606846976))],
    [held(LONG), held(9007199254740992)],
    [held(LONG), held(9007199254740993n)],
  ];
  return pairs.map(([one, other]) => `${one === other}/${Object.is(one, other)}`).join(" ");
}

function keys(): string {
  const map = new Map<unknown, string>([[held(LONG), "long"], [held(i64(5)), "five"], [held(GREATEST), "greatest"]]);
  // A `number` past 2^53 and the `i64` equal to it are one key.
  map.set(held(1152921504606846976), "large");
  const asked = [held(u64(LONG)), held(5), held(GREATEST), held(LAST_EXACT), held(i64(1152921504606846976))];
  const found = asked.map((key) => map.get(key) ?? "none");
  const set = new Set<unknown>([held(LONG), held(u64(LONG)), held(LONG + 1), held(-0), held(0)]);
  return `${found.join(" ")} ${set.size} ${[...set].map((one) => String(one)).join(" ")}`;
}

function isLong(value: unknown): value is i64 {
  return typeof value === "number";
}

/** A `number` has the nearest value, and a type guard of a native type takes the numbers that the type has. */
function narrowed(value: unknown): string {
  const near = typeof value === "number" ? `${value}` : typeof value;
  const signed = is<i64>(value) ? `${value}` : "no";
  const unsigned = is<u64>(value) ? `${value}` : "no";
  const short = is<i32>(value) ? `${value}` : "no";
  return `${near} ${signed} ${unsigned} ${short} ${tried(() => isLong(value) ? `${value}` : "no")}`;
}

function tried(read: () => string): string {
  try {
    return read();
  } catch (error) {
    return error instanceof TypeError ? "no" : "other";
  }
}

function objects(): string[] {
  const row: Row = { id: LONG, mark: GREATEST, name: "a" };
  const open: object = row;
  const copy = structuredClone(Object.values(row));
  const list: unknown = [LONG, MOST];
  const marks: unknown = [PAST, u64(3)];
  return [
    Object.values(row).map((one) => String(one)).join(" "),
    Object.entries(row).map(([key, value]) => `${key}=${String(value)}`).join(" "),
    JSON.stringify(open),
    JSON.stringify({ rows: [row], any: held(LEAST) }),
    copy.map((one) => String(one)).join(" "),
    Array.isArray(list) ? list.map((one) => String(one)).join(" ") : "",
    Array.isArray(marks) ? marks.map((one) => String(one)).join(" ") : "",
    `${held(LONG) ? "true" : "false"} ${held(i64(0)) ? "true" : "false"}`,
  ];
}

/** An array of integers seen as one of any value takes the integers that it has room for. */
function writes(): string {
  const longs: i64[] = [LONG];
  const seen: unknown[] = longs;
  seen.push(held(MOST), held(i64(7)));
  const refused = [held(PAST), held(1.5), held("text")].map((value) => tried(() => `${seen.push(value)}`));
  return `${longs.join(" ")} ${refused.join(" ")}`;
}

export function run(): string {
  const casts = [held(i64(5)), held(-1), held(LONG), held(PAST), held(1.5), held("text")].map(narrowed);
  return [...texts(), equalities(), keys(), ...casts, ...objects(), writes()].join("\n");
}
