const xs: number[] = [1];
const y = xs[0] + 1;
function g(o: { a?: number }): number {
  return o.a + 1;
}
export { y, g };
