// Returned from a function: the caller's classification of the result applies, the longest one of all callers.
interface Point {
  x: number;
}
const kept: Point[] = [];
function used(): Point {
  return { x: 1 };
}
function stored(): Point {
  return { x: 2 };
}
function both(): Point {
  return { x: 3 };
}
function through(p: Point): Point {
  return p;
}
// The server calls it for each request.
export function fetch(): number {
  kept.push(stored());
  kept.push(through(both()));
  const own = through({ x: 4 });
  return used().x + both().x + own.x;
}
