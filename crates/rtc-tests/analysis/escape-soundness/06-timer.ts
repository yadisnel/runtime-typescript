// Passed to a timer: the callback, what it captures and its arguments outlive the request.
function tick(state: { n: number }): void {
  state.n += 1;
}
// The server calls it for each request.
export function fetch(): number {
  const state = { n: 0 };
  const other = { n: 0 };
  setInterval(() => tick(state), 1000);
  tick(other);
  return other.n;
}
