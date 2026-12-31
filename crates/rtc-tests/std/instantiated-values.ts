// A generic function or class with its type arguments in place, as a value.

import { checkedAdd, i32, i64 } from "rt:num";

class Box<T> {
  constructor(readonly value: T) {}
  told(): string {
    return `box of ${typeof this.value}`;
  }
}

class Counted<T> {
  static made = 0;
  readonly items: T[];
  constructor(first: T) {
    this.items = [first];
    Counted.made += 1;
  }
  static none(): Counted<string> {
    return new Counted("none");
  }
}

class Picker {
  constructor(private readonly at: number) {}
  pick<T>(values: T[]): T | undefined {
    return values[this.at];
  }
}

function pair<A, B = number>(first: A, second: B): [A, B] {
  return [first, second];
}

function same(value: string): string;
function same<T>(value: T, times: number): T[];
function same<T>(value: T, times?: number): T | T[] {
  return times === undefined ? value : Array.from({ length: times }, () => value);
}

function marked(value: number): number;
function marked<T>(value: T, by: string): T;
function marked(value: unknown, by?: string): unknown {
  return typeof value === "string" && by !== undefined ? value + by : value;
}

const kept = <T>(value: T): (() => T) => () => value;

function each<T>(values: T[], run: (value: T) => string): string {
  return values.map(run).join(" ");
}

function shown<T>(value: T): string {
  return `<${value}>`;
}

function inside<T>(value: T): [T, T] {
  const both = pair<T, T>;
  return both(value, value);
}

function functions(): string[] {
  const made = pair<string>;
  const add = checkedAdd<i64>;
  const long: i64 = 9_007_199_254_740_993;
  const held = kept<string>;
  return [
    made("a", 1).join(),
    `${add(long, 1)}`,
    held("kept")(),
    each<i32>([1, 2], shown<i32>),
    inside("x").join(),
    inside(true).join(),
    (pair<i32, string>)(3, "called").join(),
  ];
}

function classes(): string[] {
  const Texts = Box<string>;
  const Numbers = Counted<number>;
  const text = new Texts("t");
  return [
    text.told(),
    `${text instanceof Box}`,
    `${new Numbers(4).items.length}`,
    `${Counted.made} ${Numbers.made} ${Numbers.none().items.length}`,
    new (Box<boolean>)(true).told(),
    `${Texts.name} ${Texts.length}`,
  ];
}

function methods(): string[] {
  const picker = new Picker(1);
  const many = same<string>;
  const texts = marked<string>;
  const told: (value: string, by: string) => string = marked;
  return [
    `${(picker.pick<string>)(["a", "b"])}`,
    many("m", 2).join(),
    texts("a", "!"),
    told("b", "?"),
  ];
}

export function run(): string {
  return [...functions(), ...classes(), ...methods()].join("\n");
}
