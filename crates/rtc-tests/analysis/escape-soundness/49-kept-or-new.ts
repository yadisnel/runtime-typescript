// Assigned with `??=` or `||=`: the expression gives the value that was there or the new one, and both live as long.
interface Point {
  x: number;
}
const kept: Point[] = [];
function nullish(is: boolean): Point {
  let point: Point | undefined = is ? { x: 1 } : undefined;
  return (point ??= { x: 2 });
}
function either(is: boolean): Point {
  let point: Point | null = is ? { x: 3 } : null;
  return (point ||= { x: 4 });
}
function inside(is: boolean): Point {
  const holder: { point?: Point } = is ? { point: { x: 5 } } : {};
  return (holder.point ??= { x: 6 });
}
// The server calls it for each request.
export function fetch(): number {
  kept.push(nullish(true));
  kept.push(either(true));
  kept.push(inside(true));
  let own: Point | undefined = undefined;
  return (own ??= { x: 7 }).x;
}
