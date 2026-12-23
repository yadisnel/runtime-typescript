// @filename: main.ts
import { Store, Kind, label } from "./store";
import { Part, type Shape, type Tree } from "./part";
import Whole, { Leaf } from "./leaf";
const store = new Store(3);
const size: number = store.slice(1).size;
const at: string = store.first().at();
const back: Store = store.first().store;
const kind: Kind = new Part(store, 0).kind;
const wrongKind: Kind.Small = new Part(store, 0).kind;
const text: number = label(new Part(store, 1));
const shape: Shape = { part: store.first(), next: undefined };
const nested: string = shape.part.store.first().at();
const tree: Tree = { limbs: [{ tree: { limbs: [] }, name: 1 }] };
const leaf = new Leaf(1);
leaf.grow().fall().size;
leaf.nope;
const base: Whole = leaf;
const other: Leaf = new Whole();
// @filename: store.ts
import { Part, type Limb, type Named } from "./part";
export enum Kind { Small, Large }
export class Store {
  #size: number;
  constructor(size: number) { this.#size = size; }
  get size(): number { return this.#size; }
  static isPart(value: unknown): value is Part { return value instanceof Part; }
  slice(start: number): Store { return new Store(this.#size - start); }
  first(): Part { return new Part(this, 0); }
  second(): Part { return new Part(this); }
  third(): Store { return this.first(); }
}
export function label(part: Part): string { return part.name; }
export type Holder = { limb: Limb };
export interface Titled extends Named { title: string }
const titled: Titled = { title: "a" };
const holder: Holder = { limb: { tree: { limbs: [] }, name: "a" } };
holder.limb.tree.limbs[0]?.tree.nope;
// @filename: part.ts
import { Kind, Store, label, type Holder, type Titled } from "./store";
export interface Named { name: string }
export type Tree = { limbs: Limb[] };
export type Limb = { tree: Tree; name: string };
export type Shape = { part: Part; next: Holder | undefined };
export class Part implements Named {
  readonly store: Store;
  readonly name = "part";
  readonly kind: Kind = Kind.Large;
  constructor(store: Store, place: number) { this.store = store.slice(place); }
  at(): number { return this.store.size; }
  text(): number { return label(this); }
}
const title: Titled = { name: "a", title: 1 };
const limb: number = title.name;
// @filename: leaf.ts
import { Branch } from "./branch";
export default class Whole {
  size = 1;
  leaf(): Leaf { return new Leaf(2); }
}
export class Leaf extends Branch {
  fall(): Leaf { return this; }
  override grow(): Leaf { return this; }
}
// @filename: branch.ts
import Whole, { Leaf } from "./leaf";
export class Branch extends Whole {
  constructor(readonly count: number) { super(); }
  grow(): Branch { return new Leaf(this.count); }
  own(): string { return new Leaf(1).fall().size; }
}
