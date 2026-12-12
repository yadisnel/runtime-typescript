const o: { a: number } = { a: 1, b: 2 };
function f(p: { x: string }): string {
  return p.x;
}
f({ x: "a", y: 1 });
export { o };
