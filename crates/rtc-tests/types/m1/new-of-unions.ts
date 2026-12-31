// A `new` of a union of classes makes what any of them makes, with arguments that every one of them takes.
class Circle {
  constructor(readonly radius: number) {}
}
class Label {
  constructor(readonly text: number | string) {}
}
class Name {
  constructor(readonly name: string) {}
}
class Sized {
  constructor(
    readonly width: number,
    readonly height: number,
  ) {}
}
abstract class Base {
  readonly base = 1;
}
class Derived extends Base {
  readonly own = 2;
}

declare const flag: boolean;
const list = [Circle, Label];

const made: Circle | Label = new (flag ? Circle : Label)(1);
const first: Circle | Label = new list[0]!(1);
const circle: Circle = new (flag ? Circle : Label)(1);
new (flag ? Circle : Label)("a");
new (flag ? Circle : Label)();
new (flag ? Circle : Name)(1);
new (flag ? Circle : Sized)(1);
const either: Circle | Sized = new (flag ? Circle : Sized)(1, 2);
new (flag ? Base : Derived)();
const derived: Derived = new (flag ? Derived : Derived)();
const signed: new (radius: number) => Circle | Label = flag ? Circle : Label;
const held: Circle | Label = new signed(2);

function make(kind: typeof Circle | (new (radius: number) => Label), radius: number): Circle | Label {
  return new kind(radius);
}
function makeOf<K extends typeof Circle | typeof Label>(kind: K): Circle | Label {
  return new kind(3);
}
function maybe(kind: typeof Circle | undefined): Circle {
  return new kind(1);
}

export const all = [made, first, circle, either, derived, held, make(Circle, 1), makeOf(Label), maybe(Circle)];
