// divergence: JD-048
// `JSON.stringify` gives always a text.

function told(run: () => unknown): string {
  try {
    return String(run());
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code}` : "no error";
  }
}

export function run(): string {
  return told(() => JSON.stringify(undefined));
}

console.log(run());
