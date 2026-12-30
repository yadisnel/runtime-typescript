// divergence: JD-056
// A property of a function is read after it has a value.

function told(run: () => unknown): string {
  try {
    return String(run());
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code}` : "no error";
  }
}

function counted(): number {
  return 1;
}

function early(): string {
  return told(() => counted.label);
}

const before = early();
counted.label = "count";

export function run(): string {
  return `${before} ${counted.label}`;
}

console.log(run());
