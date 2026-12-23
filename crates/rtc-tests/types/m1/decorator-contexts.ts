// What the context gives a function written as a decorator: what it decorates and the library's description of it.
@((t, c) => { const a: string = t; const b: string = c; })
class C {
  @((t, c) => { const a: string = t; const b: string = c; }) static f() {}
  @((t, c) => { const a: string = t; const b: string = c; }) #g(x: number) { return x; }
  @((t, c) => { const a: string = t; const b: string = c; }) get x() { return 1; }
  @((t, c) => { const a: string = t; const b: string = c; }) set x(v) { }
  @((t, c) => { const a: string = t; const b: string = c; }) accessor y = 1;
  @((t, c) => { const a: string = t; const b: string = c; }) z = 1;
  @((t, c) => { const a: string = t; const b: string = c; }) static #w = 1;
  @((t, c) => v => { const a: string = v; return v; }) q = 1;
}
const D = @((t, c) => {}) class { @((t, c) => {}) e = 2; };
export { C, D };
