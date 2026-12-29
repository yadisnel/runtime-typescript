// divergence: JD-120
// A `DOMException` has a text as its code.

export function run(): string {
  return `${new DOMException("stop", "AbortError").code}`;
}

console.log(run());
