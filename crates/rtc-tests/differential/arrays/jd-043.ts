// divergence: JD-043
// `Array.isArray` of a list of numbers gives a copy.

function told(run: () => unknown): string {
  try {
    return String(run());
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code}` : "no error";
  }
}

export function run(): string {
  const value: unknown = [1, 2];
  if (!Array.isArray(value)) {
    return "no list";
  }
  const list: unknown[] = value;
  return `${list.length} ${told(() => {
    list[0] = "a";
  })}`;
}

console.log(run());
