// divergence: JD-006
// A write past the end makes no holes.

function told(run: () => unknown): string {
  try {
    return String(run());
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code}` : "no error";
  }
}

export function run(): string {
  const list = [1];
  return `${told(() => {
    list[3] = 4;
  })} ${told(() => {
    list[0.5] = 4;
  })} ${list.length}`;
}

console.log(run());
