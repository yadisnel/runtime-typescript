// Captured by a closure: the value lives as long as the closure.
function apply(f: () => number): number {
  return f();
}
// The server calls it for each request.
export function fetch(): number {
  const near = { n: 1 };
  const far = { n: 2 };
  let count = 0;
  const local = (): number => near.n;
  setTimeout(() => {
    count += far.n;
  }, 10);
  return apply(local) + count;
}
