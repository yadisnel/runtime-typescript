// divergence: JD-154
// The change of `Array.from` for a place that has no value.

export function run(): string {
  const items: ArrayLike<number> = { length: 2, 1: 5 };
  try {
    return Array.from(items, (value) => String(value)).join();
  } catch (error) {
    return error instanceof TypeError ? "TypeError" : "another error";
  }
}

console.log(run());
