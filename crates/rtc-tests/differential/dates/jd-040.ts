// divergence: JD-040
// A date is read in the formats of the standard only.

export function run(): string {
  return ["12/22/2026", "Dec 22, 2026", "2026-02-30"].map((text) => String(Date.parse(text))).join();
}

console.log(run());
