// divergence: JD-067
// A field that the constructor of the superclass reads has no value.

function told(run: () => unknown): string {
  try {
    return String(run());
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code}` : "no error";
  }
}

class Base {
  readonly text: string;
  constructor() {
    this.text = told(() => this.size());
  }
  size(): number {
    return 0;
  }
}

class Sized extends Base {
  readonly width: number = 3;
  override size(): number {
    return this.width;
  }
}

export function run(): string {
  return new Sized().text;
}

console.log(run());
