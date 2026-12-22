class Box<T> {
  constructor(readonly value: T) {}
  read(): () => T {
    return () => this.value;
  }
}

class Named<T> extends Box<T> {
  name(): string {
    return `named ${typeof this.value}`;
  }
}

function same<T>(value: T): T {
  return value;
}

export function run(): string {
  const values: unknown[] = [1, "two", null];
  const lines: string[] = [];
  for (const value of values) {
    const named = new Named(same(value));
    lines.push(`${named.name()} ${typeof named.read()()}`);
  }
  return lines.join("\n");
}
