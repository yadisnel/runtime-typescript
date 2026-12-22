// Passed to a timer: the callback, what it captures and its arguments outlive the request.
function tick(state: { n: number }): void {
  state.n += 1;
}
export default {
  fetch(): number {
    const state = { n: 0 };
    const other = { n: 0 };
    setInterval(() => tick(state), 1000);
    tick(other);
    return other.n;
  },
};
