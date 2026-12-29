// divergence: JD-081
// A tuple has room for values of its type.

function told(run: () => unknown): string {
  try {
    return String(run());
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code}` : "no error";
  }
}

export function run(): string {
  const made: { pair: [string, number] } = { pair: ["a", 1] };
  const open: { pair: [string | number, unknown] } = made;
  return told(() => {
    open.pair[0] = 1;
    return made.pair.length;
  });
}

console.log(run());
