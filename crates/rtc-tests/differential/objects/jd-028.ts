// divergence: JD-028
// A function is always frozen.

export function run(): string {
  return String(Object.isFrozen(() => 1));
}

console.log(run());
