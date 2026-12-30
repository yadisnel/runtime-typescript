// A number with a refinement is a number of its type: it converts and it operates as one without it.
import type { Max, Min } from "rt:validate";

type Units = i32 & Min<0>;
type Percent = u8 & Max<100>;

function half(value: number): number {
  return value / 2;
}

function twice(value: Units): i32 {
  return value * 2;
}

function shown(value: string | number): string {
  return typeof value === "number" ? `number ${value}` : value;
}

function same<T extends Units>(value: T): i32 {
  return value + 1;
}

export async function run(): Promise<string> {
  const units: Units = 7;
  const percent: Percent = 90;
  const asNumber: number = units;
  const wide: i64 = units;
  const either: number | string = units;
  const list: number[] = [units, 1.5];
  const kept: i32 = units * units;
  const maybe: Units | null = percent > 50 ? units : null;
  return [
    asNumber / 4,
    wide * 2,
    shown(either),
    shown(percent),
    list.join(),
    kept,
    units + percent,
    half(units),
    twice(units),
    same(units),
    -units,
    units | 8,
    units > percent,
    units / 2,
    maybe === null ? "none" : maybe - 1,
  ].join(" ");
}
