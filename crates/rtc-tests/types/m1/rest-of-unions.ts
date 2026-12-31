// What an object pattern leaves of each member of a union.
type S = { k: "a"; n: number } | { k: "b"; s: string } | { k: "c" };
function a({ k, ...r }: S): void {
  const x: number = r;
}
function b(v: S): void {
  const { k, ...r } = v;
  const x: number = r;
  if ("n" in r) {
    const y: string = r.n;
  }
}
function c(v: S): void {
  const { ...r } = v;
  if (r.k === "a") {
    const y: string = r.n;
  }
}
function d(v: { a: 1; b: 2 } | { a: 1; b: 3 }): void {
  const { a, ...r } = v;
  const x: 4 = r.b;
}
export {};
