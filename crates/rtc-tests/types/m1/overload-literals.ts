// Where an object literal that no overload takes is wrong, as the last overload sees it.
interface Options {
  a?: "x" | "y" | undefined;
  b?: "z" | undefined;
}
declare function f(l: string, o?: Options): string;
declare function f(l?: string | number, o?: Options): string;
f("es", { a: "x", b: 3 });
declare function g(l: string, o?: Options): string;
declare function g(l: number, o?: Options): string;
g("es", { a: "x", b: 3 });
interface P { a: "x"; b: string }
declare function h(l: string, o: P): string;
declare function h(l: number, o: P): string;
h("es", { a: "x", b: 3 });
export {};
