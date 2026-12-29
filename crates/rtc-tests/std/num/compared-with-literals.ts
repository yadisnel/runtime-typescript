// An integer that a comparison leaves with the literals of a `number` (009).
import { i32, i64, u8 } from "rt:num";

const NONE = 0;
const SOME = 1;

function named(kind: i64): string {
  if (kind !== NONE && kind !== SOME) {
    return `other ${kind}`;
  }
  const name = kind === NONE ? "none" : "some";
  const next: i64 = kind;
  return `${name} ${kind} ${next + 1}`;
}

function one(value: i32, small: u8): string {
  if (value === -1 && small === 7) {
    return `${value + small} ${[value, small].join(" ")}`;
  }
  return "no";
}

export function run(): string {
  return [named(0), named(1), named(9007199254740993), one(-1, 7), one(1, 7)].join("\n");
}
