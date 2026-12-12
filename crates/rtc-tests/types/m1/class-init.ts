class A {
  a: number;
  b = this.a;
  c = () => this.a;
  d = this.e;
  e = 1;
  #f;
  constructor() {
    this.a = 1;
  }
}
class B extends A {
  x = this.a;
}
class C {
  a!: number;
  b = this.a;
}
class D {
  constructor();
}
class Base {
  size = 1;
}
class Derived extends Base {
  constructor(public size: number) {
    super();
  }
}
export { A, B, C, D, Derived };
