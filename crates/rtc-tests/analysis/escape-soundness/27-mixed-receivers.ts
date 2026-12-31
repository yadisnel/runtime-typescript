// What a call on a value of several kinds keeps or gives is that of each kind it may be.
interface Stack {
  push(value: { at: number }): number;
}
interface Sized {
  readonly length: number;
}
let kept: Sized = "none";
let first: { at: number }[] = [];
// The server calls it for each request.
export function fetch(request: Request): number {
  const list: { at: number }[] = [];
  const stack: Stack = list;
  stack.push({ at: 1 });
  first = [list[0]!];
  const text = request.url + "!";
  kept = text;
  const lost = request.url + "?";
  const read: Sized = lost;
  return read.length + kept.length + first.length;
}
