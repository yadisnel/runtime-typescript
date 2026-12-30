// @environment
// divergence: JD-002
// Integers have their size.

function told(run: () => unknown): string {
  try {
    return String(run());
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code}` : "no error";
  }
}

export function run(): string {
  let big: i32 = 2147483647;
  return told(() => {
    big += 1;
    return big;
  });
}

console.log(run());
