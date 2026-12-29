// divergence: JD-046
// An object has room for the values it was made with.

function told(run: () => unknown): string {
  try {
    return String(run());
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code}` : "no error";
  }
}

export function run(): string {
  const made = { a: [1] };
  const wide: { a: unknown } = made;
  return told(() => {
    wide.a = undefined;
  });
}

console.log(run());
