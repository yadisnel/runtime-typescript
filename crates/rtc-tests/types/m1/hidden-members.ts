// A literal is no object of a class with a private or a protected member.
class A {
  constructor(private readonly z: number) {}
}
class B {
  protected z = 1;
}
class C {
  private z?: number;
}
class D {
  z = 1;
}
const a: A = { z: 1 };
const b: B = { z: 1 };
const c: C = {};
const d: D = { z: 1 };
const e: A = { z: "a" };
const f: C = { z: 1 };
const g: { a: A } = { a: { z: 1 } };
const h: B[] = [{ z: 1 }];
function i(v: A | string): void {}
i({ z: 1 });
function j(v: B): void {}
j({ z: 1 });
const k: A = { ...new A(1) };
export {};
