// A local variable, and an argument of a function that does not keep it: no effect on the allocation.
function total(p: { x: number; y: number }): number {
  return p.x + p.y;
}
function area(): number {
  const point = { x: 1, y: 2 };
  const twice = [point];
  return total(point) + twice.length;
}
// The server calls it for each request.
export function fetch(): number {
  return area();
}
