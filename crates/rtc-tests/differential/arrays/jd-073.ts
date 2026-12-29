// divergence: JD-073
// `Array.isArray` believes the declared type.

function told(run: () => unknown): string {
  try {
    return String(run());
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code}` : "no error";
  }
}

function first(value: string[] | Iterable<number>): string {
  return Array.isArray(value) ? told(() => value[0]) : "no list";
}

export function run(): string {
  return first([1]);
}

console.log(run());
