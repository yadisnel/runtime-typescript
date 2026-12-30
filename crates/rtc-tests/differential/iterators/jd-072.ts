// divergence: JD-072
// A name without a value.

function told(run: () => unknown): string {
  try {
    return String(run());
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code}` : "no error";
  }
}

function kind<T>(items: Iterable<T>): string {
  return typeof items === "string" ? told(() => `${items}`) : "list";
}

export function run(): string {
  return kind<string>("ab");
}

console.log(run());
