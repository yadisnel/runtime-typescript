// divergence: JD-022
// A text of `JSON.parse` has 512 levels at most.

function told(run: () => unknown): string {
  try {
    return String(run());
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code}` : "no error";
  }
}

export function run(): string {
  const text = `${"[".repeat(600)}${"]".repeat(600)}`;
  return told(() => Array.isArray(JSON.parse(text)));
}

console.log(run());
