function greet(name: string, greeting = "hello", times?: number): string {
  return `${greeting} ${name}${times}`;
}

function fact(n: number): number {
  return n <= 1 ? 1 : n * fact(n - 1);
}

function early(n: number): number | undefined {
  if (n > 0) {
    return n;
  }
}

function nothing(): void {
  return;
}

export function run(): string {
  const comma = (nothing(), 4);
  return greet("a") + greet("b", "bye") + greet("c", undefined, 3) + fact(10) + early(1) + early(0) + comma + void 0;
}
