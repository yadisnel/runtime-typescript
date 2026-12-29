// divergence: JD-054
// A tuple does not grow through an interface.

function told(run: () => unknown): string {
  try {
    return String(run());
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code}` : "no error";
  }
}

interface Growing {
  readonly length: number;
  push(item: number): number;
}

export function run(): string {
  const pair: [number, number] = [1, 2];
  const growing: Growing = pair;
  return `${told(() => growing.push(3))} ${pair.length}`;
}

console.log(run());
