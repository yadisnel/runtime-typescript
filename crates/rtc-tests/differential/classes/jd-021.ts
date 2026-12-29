// divergence: JD-021
// A method read as a value has no object.

function told(run: () => unknown): string {
  try {
    return String(run());
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code}` : "no error";
  }
}

class Named {
  constructor(readonly name: string) {}
  hello(): string {
    return `hello ${this.name}`;
  }
}

export function run(): string {
  const { hello } = new Named("Ana");
  return told(() => hello());
}

console.log(run());
