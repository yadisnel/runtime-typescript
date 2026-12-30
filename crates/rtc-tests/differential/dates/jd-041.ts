// divergence: JD-041
// `toJSON` of an invalid date throws.

function told(run: () => unknown): string {
  try {
    return String(run());
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code}` : "no error";
  }
}

export function run(): string {
  return told(() => new Date(NaN).toJSON());
}

console.log(run());
