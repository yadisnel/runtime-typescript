// divergence: JD-015
// `x!` checks its value.

function told(run: () => unknown): string {
  try {
    return String(run());
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code}` : "no error";
  }
}

function none(): number | undefined {
  return undefined;
}

export function run(): string {
  return told(() => none()!);
}

console.log(run());
