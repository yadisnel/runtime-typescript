// divergence: JD-059
// A variable that nothing gave a value cannot be read.

function told(run: () => unknown): string {
  try {
    return String(run());
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code}` : "no error";
  }
}

let later: number;

function read(): number {
  return later;
}

function give(): void {
  later = 1;
}

export function run(): string {
  const before = told(read);
  give();
  return `${before} ${told(read)}`;
}

console.log(run());
