type Switch = { on: true; level: number } | { on: false; level: number };
type Kind = { kind: "a"; size: number } | { kind: "b"; size: number } | { kind: "c"; size: string };

declare const flag: { on: boolean; level: number };
const switched: Switch = flag;

declare const either: { kind: "a" | "b"; size: number };
const kinded: Kind = either;

declare const mixed: { kind: "a" | "c"; size: number };
const wrong: Kind = mixed;

// A class is split by its discriminants too, and one value may be a whole type.
class Cell {
  constructor(public value: string | undefined) {}
}
class Box<T> {
  constructor(
    public kind: "a" | "b",
    public held: T,
  ) {}
}
type Slot = { value: string } | { value: undefined };
type Boxes = { kind: "a"; held: string } | { kind: "b"; held: string };
type Mixed = { kind: "a"; held: string } | { kind: "b"; held: number };
const slot: Slot = new Cell("a");
const boxed: Boxes = new Box("a", "x");
const unfit: Mixed = new Box("a", "x"); // A box of kind "b" holds a number.

// A property that may be missing counts as `undefined`.
declare const missing: { value?: string };
const open: Slot = missing;

// Several discriminants at once.
type Two = { a: true; b: "x" } | { a: true; b: "y" } | { a: false; b: "x" } | { a: false; b: "y" };
declare const two: { a: boolean; b: "x" | "y" };
declare const wider: { a: boolean; b: "x" | "z" };
const both: Two = two;
const neither: Two = wider;

// Without a member that holds one value there is nothing to split by.
declare const plain: { value: string | number };
const split: { value: string } | { value: number } = plain;

export { slot, boxed, unfit, open, both, neither, split, switched, kinded, wrong };
