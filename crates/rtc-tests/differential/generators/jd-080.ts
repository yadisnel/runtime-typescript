// divergence: JD-080
// A closed generator has no value.

function told(run: () => unknown): string {
  try {
    return String(run());
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code}` : "no error";
  }
}

function* count(): Generator<number, string> {
  yield 1;
  return "end";
}

export function run(): string {
  const steps = count();
  steps.next();
  steps.next();
  const last = steps.next();
  return `${last.done} ${told(() => last.value)}`;
}

console.log(run());
