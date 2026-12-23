import { HashMap, type Hashable, type Hasher } from "rt:collections";

type Point = { x: number; y: number };

interface Place {
  name: string;
  at: Point;
  tag?: string;
}

type Shape = { kind: "circle"; radius: number } | { kind: "square"; side: number };

/** A list that may contain itself: it reads its own value and no further. */
class Node implements Hashable {
  next: Node | null = null;

  constructor(readonly value: string) {}

  hash(h: Hasher): void {
    h.writeString(this.value);
    h.writeI64(this.next === null ? 0 : 1);
  }

  equals(other: Node): boolean {
    return this.value === other.value && (this.next === null) === (other.next === null);
  }
}

/** Two readings are the same when they round to the same tenth. */
class Reading {
  constructor(readonly value: number) {}

  private tenths(): number {
    return Math.round(this.value * 10);
  }

  hash(h: Hasher): void {
    h.writeF64(this.tenths());
    if (h.finish() !== h.finish()) {
      throw new Error("a hash that changes");
    }
  }

  equals(other: Reading): boolean {
    return this.tenths() === other.tenths();
  }
}

/** Whether a map finds the value of `one` with `other`. */
function finds<K>(one: K, other: K): boolean {
  const map = new HashMap<K, number>();
  map.set(one, 1);
  return map.get(other) === 1;
}

function properties(): string {
  const at = { x: 1, y: 1 };
  const wide = { name: "a", at, other: 5 };
  return [
    finds<Place>({ name: "a", at }, { name: "a", at: { x: 1, y: 1 } }),
    finds<Place>({ name: "a", at, tag: "t" }, { name: "a", at }),
    finds<Place>({ name: "a", at, tag: "t" }, { name: "a", at, tag: "t" }),
    finds<Place>(wide, { name: "a", at }),
    finds<Shape>({ kind: "circle", radius: 2 }, { kind: "circle", radius: 2 }),
    finds<Shape>({ kind: "circle", radius: 2 }, { kind: "square", side: 2 }),
    finds<Point | string | null>({ x: 1, y: 2 }, { x: 1, y: 2 }),
    finds<Point | string | null>("a", null),
  ].join(" ");
}

function own(): string {
  const one = new Node("a");
  one.next = one;
  const other = new Node("a");
  other.next = new Node("b");
  return [
    finds(one, one),
    finds(one, other),
    finds(one, new Node("a")),
    finds<{ node: Node; at: number }>({ node: one, at: 1 }, { node: other, at: 1 }),
    finds<{ node: Node; at: number }>({ node: one, at: 1 }, { node: other, at: 2 }),
    finds<Node | null>(one, null),
    finds(new Reading(1.52), new Reading(1.48)),
    finds(new Reading(1.52), new Reading(1.58)),
  ].join(" ");
}

export function run(): string {
  return `${properties()}\n${own()}`;
}
