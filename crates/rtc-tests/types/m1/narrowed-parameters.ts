// A type parameter narrowed by a condition is the parameter and what the condition says at once: `T & object`,
// `T & string`, `T & {}`. It keeps being a `T`, and has the members of the other side.
export function read<T>(value: T): unknown {
  if (typeof value === "object" && value !== null && "data" in value) {
    const same: T = value;
    void same;
    const wrong: number = value.data;
    void wrong;
    return value.data;
  }
  return value;
}

export function object<T>(value: T): object {
  if (typeof value === "object") {
    const maybe: object = value;
    return maybe;
  }
  if (typeof value === "object" && value) {
    return value;
  }
  return value;
}

export function text<T>(value: T): string {
  if (typeof value === "string") {
    const same: T = value;
    void same;
    return value.toUpperCase();
  }
  if (typeof value === "number") {
    const half: number = value / 2;
    return value;
  }
  return "";
}

export function present<T>(value: T): object | string | number | boolean | bigint | symbol {
  if (value) {
    return value;
  }
  if (value != null) {
    return value;
  }
  return value;
}

export function limited<T extends string | number>(value: T): number {
  if (typeof value === "string") {
    value.missing;
    return value.length;
  }
  return value;
}

interface Named {
  name: string;
}
interface Aged {
  age: number;
}

export function both<T extends Named>(value: T & Aged, other: Aged): Named & Aged {
  const age: number = value.age;
  const name: string = value.name;
  const plain: T = value;
  const missing: T & Aged = other;
  const whole: Named & Aged = value;
  value.other;
  void [age, name, plain, missing, whole];
  return value;
}

type Tagged = string & { readonly tag: "id" };
export function tagged(id: Tagged, plain: string): Tagged {
  const text: string = id;
  const tag: "id" = id.tag;
  const size: number = id.length;
  void [text, tag, size];
  return plain;
}

type Never = string & number;
export const never: Never = "a";
type Choice = ("a" | "b" | 1) & string;
export const choice: Choice = "a";
export const other: Choice = 1;
type Merged = { a: string | number } & { a: string };
export const merged: Merged = { a: "x" };
export const unmerged: Merged = { a: 1 };

// A parameter with a union for its constraint is what a condition leaves of it, and is still the parameter.
export function filled<T extends string | undefined>(value: T): string {
  if (value === undefined) {
    return "";
  }
  return value;
}
export function second<T extends "a" | "b">(value: T): "b" {
  if (value === "b") {
    return value;
  }
  const first: "b" = value;
  return first;
}
export function itself<T extends string | number>(value: T): T {
  return typeof value === "string" ? value : value;
}
type OneOrTwo = 1 | 2;
export function one<T extends OneOrTwo>(value: T): OneOrTwo & T {
  return value;
}

// A marked primitive is one: it is told by its tag, compared with the values of the primitive and has its members.
type Hash = string & { readonly mark: true };
export function size(hash: Hash): number {
  if (typeof hash !== "string") {
    return 0;
  }
  switch (hash) {
    case "":
      return 0;
    case 1:
      return 1;
  }
  const flag: true = hash.mark;
  return flag ? hash.length : hash.size;
}

// `this` in a member of an intersection is the intersection, and an interface extends each of its parts.
interface Chain {
  link(): this;
  extend<T>(more: T): this & T;
}
interface Counted {
  count: number;
}
type Both = Chain & Counted;
interface Listed extends Both {
  title: string;
}
type Rows = Counted & string[];
interface Table extends Rows {
  title: string;
}
export function chained(both: Both, listed: Listed, table: Table): number {
  const extended = listed.extend({ id: 67 }).extend({ tag: "x" });
  const text: string = extended.id;
  void text;
  void extended.tag;
  table.push("a", 1);
  return both.link().link().count + listed.link().title + table.count;
}

// A value equal to `null` or to a literal is both.
export function empty<T>(value: T, other: T): T & null {
  if (value === null) {
    return value;
  }
  if (other == undefined) {
    return other;
  }
  return value;
}
// What `in` asks for is an object: a condition leaves the objects of the constraint.
export function named<T extends string | { name: string }>(value: T): string {
  if (typeof value === "object" && "name" in value) {
    return value.name;
  }
  return "name" in value ? "" : "";
}
export function a1<T>(value: T): number { if (value === null) { return value; } return 1; }
export function b1<T>(value: T): number { if (value == null) { return value; } return 1; }
export function c1<T extends string | null>(value: T): number { if (value === null) { return value; } return 1; }
export function d1<T>(value: T): T & null { if (value === null) { return value; } throw new Error(); }
export function e1<T>(value: T): number { if (value === "a") { return value; } return 1; }
export function f1<T extends string>(value: T): number { if (value === "a") { return value; } return 1; }
export function g1<T extends string>(value: T): T & "a" { if (value === "a") { return value; } throw new Error(); }
export function alike<T, U, V extends { name: string }>(left: T, right: U, held: V, object: { name: string }): boolean {
  return left === right || left === object || held === object || left === held || held === "a";
}
export function reached<T, U extends T | string, V extends U>(first: T, second: U, third: V): boolean {
  return first === second || third === first;
}
