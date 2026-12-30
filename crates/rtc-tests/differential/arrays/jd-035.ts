// divergence: JD-035
// A list has room for values of its type.

function told(run: () => unknown): string {
  try {
    return String(run());
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code}` : "no error";
  }
}

export function run(): string {
  const texts: string[] = ["a"];
  const wide: (string | number)[] = texts;
  return told(() => {
    wide[0] = 1;
    return texts.length;
  });
}

console.log(run());
