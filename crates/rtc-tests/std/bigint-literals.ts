type Step = -1n | 0n | 1n;
type Size = 1n | 2n | 3;
type Shape = { kind: 1n; side: bigint } | { kind: 2n; name: string };

const LIMITS = [0x10n, 1_000n, -5n] as const;

function direction(value: bigint): Step {
  if (value === 0n) {
    return value;
  }
  return value > 0n ? 1n : -1n;
}

function sizeName(size: Size): string {
  if (size === 1n) {
    return `small ${size}`;
  }
  switch (size) {
    case 2n:
      return `medium ${size}`;
    default: {
      const last: 3 = size;
      return `large ${last}`;
    }
  }
}

function area(shape: Shape): string {
  return shape.kind === 1n ? (shape.side * shape.side).toString() : shape.name;
}

function orElse(value: 0n | 7n, other: string): string {
  return `${value || other} ${value && other} ${!value}`;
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
  const after = ++current;
  current--;
  return `${before} ${after} ${--current} ${typeof current}`;
}

function countTo(limit: 3n | 4n): string {
  let count = 0n;
  const seen: bigint[] = [];
  while (count < limit) {
    seen.push(count);
    count += 1n;
  }
  return seen.join();
}

function isOne(value: string | bigint | number): boolean {
  return value === 1n;
}

export function run(): string {
  const one = 1n;
  let next = one;
  next += 41n;
  const text: "16" = `${16n}` as const;
  return [
    `${direction(0n)} ${direction(12n)} ${direction(-3n)}`,
    `${sizeName(1n)}, ${sizeName(2n)}, ${sizeName(3)}`,
    `${area({ kind: 1n, side: 12_345_678_901n })} ${area({ kind: 2n, name: "circle" })}`,
    `${orElse(0n, "none")} ${orElse(7n, "none")}`,
    `${negate(5n)} ${negate(5)} ${negate(-0n)} ${typeof negate(1n)} ${typeof negate(1)}`,
    `${invert(5n)} ${invert(5)} ${invert(-1n)} ${typeof invert(1n)} ${typeof invert(1.5)}`,
    `${around(1n)}, ${around(1.5)}, ${around(2n ** 64n)}`,
    countTo(3n),
    `${LIMITS[0]},${LIMITS[1]},${LIMITS[2]} ${LIMITS[0] === 16n} ${next} ${text}`,
    `${isOne(1n)} ${isOne(1)} ${isOne("1")}`,
  ].join("\n");
}
