// divergence: JD-030
// A property with only a setter has no value.

function told(run: () => unknown): string {
  try {
    return String(run());
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code}` : "no error";
  }
}

class Box {
  held = 0;
  set size(value: number) {
    this.held = value;
  }
}

export function run(): string {
  const box = new Box();
  box.size = 2;
  return `${box.held} ${told(() => box.size)}`;
}

console.log(run());
