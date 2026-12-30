// divergence: JD-061
// `structuredClone` keeps the class.

function told(run: () => unknown): string {
  try {
    return String(run());
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code}` : "no error";
  }
}

class Point {
  constructor(readonly x: number) {}
}

export function run(): string {
  const copy: unknown = structuredClone(new Point(1));
  return `${copy instanceof Point} ${JSON.stringify(copy)} ${told(() => structuredClone(() => 1))}`;
}

console.log(run());
