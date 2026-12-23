function sign(value: bigint): bigint {
  if (value === 0n) {
    return value;
  }
  const kept: bigint = value;
  return kept > 0n ? 1n : -1n;
}

function either(value: bigint | string): string {
  if (value !== 1n) {
    return `not one: ${value}`;
  }
  const one: bigint = value;
  return `one: ${one}`;
}

function named(value: bigint): string {
  switch (value) {
    case 0n:
      return "zero";
    case 1n:
      return "one";
    default:
      return `other: ${value}`;
  }
}

function countDown(from: bigint): number {
  let left = from;
  let steps = 0;
  while (left !== 0n) {
    left -= 1n;
    steps += 1;
  }
  return steps;
}

function below<T extends number>(value: T, limit: bigint): boolean {
  return value < limit;
}

export function run(): string {
  return [
    `${sign(0n)} ${sign(5n)} ${sign(-5n)}`,
    `${either(1n)} ${either(2n)} ${either("1")}`,
    `${named(0n)} ${named(1n)} ${named(12345678901234567890n)}`,
    `${countDown(0n)} ${countDown(3n)}`,
    `${below(1, 2n)} ${below(2.5, 2n)} ${below(Number.NaN, 2n)}`,
  ].join("\n");
}
