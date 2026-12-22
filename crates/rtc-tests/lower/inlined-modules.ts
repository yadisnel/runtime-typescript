// @filename: shapes.ts
export interface Named {
  name: string;
  next?: Named;
}

export class Base {
  constructor(readonly id: number) {}

  label(): string {
    return `base ${this.id}`;
  }
}

export class Derived extends Base {
  override label(): string {
    return `derived ${this.id}`;
  }
}

let made = 0;

export function make(kind: string): Base {
  made += 1;
  return kind === "derived" ? new Derived(made) : new Base(made);
}

export function named(name: string, next?: Named): Named {
  return next === undefined ? { name } : { name, next };
}

export function either(flag: boolean): number | string | Named {
  if (flag) {
    return made;
  }
  return made > 2 ? named("many") : "few";
}

export function twice(n: number): number {
  return once(n) + once(n);
}

function once(n: number): number {
  return n + made;
}

export function adder(by: number): (n: number) => number {
  return (n) => n + by;
}
// @filename: main.ts
import { adder, Base, Derived, either, make, named, twice } from "./shapes.ts";

function shown(value: number | string | { name: string }): string {
  return typeof value === "object" ? value.name : `${value}`;
}

export function run(): string {
  const all: Base[] = [make("base"), make("derived")];
  const few = shown(either(false));
  const count = shown(either(true));
  const last = make("derived");
  const chain = named("a", named("b"));
  const labels = all.map((one) => one.label()).join(",");
  return `${labels} ${few} ${count} ${shown(either(false))} ${last instanceof Derived} ${chain.next?.name} ${twice(1)} ${adder(2)(3)}`;
}
