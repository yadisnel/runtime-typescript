// divergence: JD-071
// An array that holds itself has no text.

function told(run: () => unknown): string {
  try {
    return String(run());
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code}` : "no error";
  }
}

type Nested = (number | Nested)[];

export function run(): string {
  const list: Nested = [1];
  list.push(list);
  return told(() => list.join());
}

console.log(run());
