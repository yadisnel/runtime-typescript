// divergence: JD-020
// A `bigint` has 2^20 bits at most.

function told(run: () => unknown): string {
  try {
    return String(run());
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code}` : "no error";
  }
}

export function run(): string {
  return told(() => (1n << 1048580n) > 0n);
}

console.log(run());
