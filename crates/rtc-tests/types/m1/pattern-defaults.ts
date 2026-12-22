function foo<T extends "foo">(f: (x: T) => T) { return f; }
let f = foo(x => x);
let fr = f("foo");
let g: number = foo((x => x));
function f1({ a = "x" }: { a?: number }) { return a; }
let { b = "x" }: { b?: number } = {};
function f3({ show = v => v.length }: { show?: (x: string) => number }) { return show; }
let { c = (v: number) => v } = { c: (x: string) => x };
for (let [v] of v) { }
for (let v2 of v2) { }
class A { x() {} } class B extends A { m() { super.x = () => {}; ({ f: super.x } = { f: () => {} }); } }
export {};
