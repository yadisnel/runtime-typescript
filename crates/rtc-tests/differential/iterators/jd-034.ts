// divergence: JD-034
// A list of another type is no `Iterable<T>`.

function told(run: () => unknown): string {
  try {
    return String(run());
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code}` : "no error";
  }
}

function isTexts(value: unknown): value is Iterable<string> {
  return Array.isArray(value);
}

export function run(): string {
  const list: unknown = [1, 2];
  return told(() => isTexts(list) ? [...list].length : "no list");
}

console.log(run());
