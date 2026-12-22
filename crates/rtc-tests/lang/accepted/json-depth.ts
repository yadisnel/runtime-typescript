// milestone: M1
// divergence: JD-022
// Nesting deeper than 512 levels is refused.
function attempt(depth: number): void {
  try {
    const value: unknown = JSON.parse("[".repeat(depth) + "]".repeat(depth));
    console.log(depth, Array.isArray(value));
  } catch (e) {
    console.log(depth, e instanceof SyntaxError, e instanceof Error && "code" in e ? String(e.code) : "none");
  }
}
attempt(512);
attempt(513);
