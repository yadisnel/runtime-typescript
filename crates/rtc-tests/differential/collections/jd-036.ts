// divergence: JD-036
// A `Set` takes values of its type.

function told(run: () => unknown): string {
  try {
    return String(run());
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code}` : "no error";
  }
}

export function run(): string {
  const texts = new Set<string>(["a"]);
  const wide: Set<string | number> = texts;
  return `${told(() => wide.add(1).size)} ${wide.has(1)} ${texts.size}`;
}

console.log(run());
