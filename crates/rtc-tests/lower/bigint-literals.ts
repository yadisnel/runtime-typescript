type Shape = { kind: 1n; side: number } | { kind: -2n; name: string };

function side(shape: Shape): number {
  return (shape as { kind: 1n; side: number }).side;
}

function negate(value: number | bigint): number | bigint {
  return -value;
}

function invert(value: number | bigint): number | bigint {
  return ~value;
}

function around(value: number | bigint): string {
  let current = value;
  const before = current++;
  const after = --current;
  return `${before} ${++current} ${after}`;
}

function named(value: 1n | 2n | 3): string {
  if (value === 1n) {
    return "one";
  }
  switch (value) {
    case 2n:
      return "two";
    default:
      return `rest ${value}`;
  }
}

function orElse(value: 0n | 7n): string {
  return `${value || "none"} ${value && "some"}`;
}

export function run(): string {
  return [
    side({ kind: 1n, side: 4 }),
    negate(5n),
    negate(5),
    invert(5n),
    invert(5),
    around(1n),
    around(1.5),
    named(1n),
    named(2n),
    named(3),
    orElse(0n),
    orElse(7n),
  ].join();
}
