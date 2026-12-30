// divergence: JD-074
// A number behind an interface that it fits, where one of optional properties is asked for.

interface Size {
  width?: number;
}

interface Shown extends Size {
  toString(): string;
}

function width(size: Size): string {
  return String(size.width);
}

function told(run: () => unknown): string {
  try {
    return String(run());
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code}` : "no error";
  }
}

export function run(): string {
  const all: Shown[] = [{ width: 1 }, 5];
  return all.map((shown) => told(() => width(shown))).join();
}

console.log(run());
