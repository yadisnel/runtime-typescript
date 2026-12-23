// A `bigint` that is not a literal is still a `bigint`, and may be any other one.
export function sign(value: bigint): bigint {
  if (value === 0n) {
    return value;
  }
  const kept: bigint = value;
  return kept > 0n ? 1n : -1n;
}

export function either(value: bigint | string): string {
  if (value !== 1n) {
    const left: string = value;
    return left;
  }
  const one: bigint = value;
  return one.toString();
}

export function named(value: bigint): string {
  switch (value) {
    case 0n:
      return "zero";
    case 1n:
      return "one";
    default: {
      const other: bigint = value;
      return other.toString();
    }
  }
}

export function matches(value: RegExp | null, other: RegExp): boolean {
  if (value !== /a/) {
    const none: null = value;
    return none === null;
  }
  return value.test("a") && other.test("b");
}
