// The type arguments of a base class that a call makes.
class Plain {}
class Holder<T> {
  held!: T;
}
class Pair<T, U = string> {
  first!: T;
  second!: U;
}
declare function plain(): typeof Plain;
declare function generic(): typeof Holder;
declare function optional(): typeof Pair;
export class A extends plain()<number> {} // It takes none.
export class B extends generic()<number, string> {} // It takes one.
export class C extends generic() {} // It takes one.
export class D extends generic()<number> {}
export class E extends optional()<number> {}
export class F extends optional() {} // It takes one or two.
