// Texts made of literal types and of the members of an enum.
type Foo1 = { kind: 'a', a: number } | { kind: 'b' } | { kind: never };
export function f1(foo: Foo1) { if (foo.kind === 'a') { const z: 0 = foo; foo.a; } else { const z: 0 = foo; } }
export function f2(a: boolean, b: boolean) { switch (true) { case a || b: break; case b: { const z: 0 = b; break; } case a === true: break; } }
export function f3(s: Foo1) { switch (true) { case s.kind === "a": break; case s.kind === "a": break; } }
export function f4(a: boolean) { switch (true) { case a: break; case a: { const z: 0 = a; break; } } }
enum K { cat = "cat", dog = "dog" }
type An = { type: `${K.cat}`; m: string } | { type: `${K.dog}`; b: string };
export function f5(a: An) { const z: 0 = a.type; if (a.type === K.cat) { a.m; } else if (a.type === K.dog) { a.b; } else { const n: never = a; } }
export function f6(a: An) { switch (a.type) { case `${K.cat}`: a.m; break; case `${K.dog}`: a.b; break; default: { const n: never = a; } } }
export function f7(a: An) { switch (a.type) { case K.cat: a.m; break; case K.dog: a.b; break; default: { const n: never = a; } } }
