function attempt(work: () => bigint): string {
  try {
    return work().toString();
  } catch (error) {
    return error instanceof Error ? error.name : "other";
  }
}

function operators(a: bigint, b: bigint): string {
  const results = [a + b, a - b, a * b, a / b, a % b, a & b, a | b, a ^ b, a << 3n, a >> 2n, -a, ~a];
  return results.join(" ");
}

function orders(a: bigint, b: bigint, n: number): string {
  const exact = [a < b, a <= b, a > b, a >= b, a === b, a !== b];
  const mixed = [a < n, a <= n, a > n, a >= n, n < a, n <= a, n > a, n >= a];
  return `${exact.join()} ${mixed.join()}`;
}

function counted(): string {
  let total = 0n;
  let last = 0n;
  for (let i = 1n; i <= 30n; i++) {
    total += i ** 3n;
    last = i--;
    i += 1n;
  }
  total *= -1n;
  return `${total} ${last}`;
}

export function run(): string {
  const large = 2n ** 70n;
  const flag: boolean = large > 1n;
  const lines = [
    operators(17n, 5n),
    operators(-large, 12_345_678_901_234_567_890n),
    orders(3n, 4n, 3),
    orders(large, large, 3.5),
    orders(0n, -1n, Number.NaN),
    counted(),
    `${BigInt("  0xff ")} ${BigInt("-42")} ${BigInt("")} ${BigInt(2 ** 60)} ${BigInt(true)} ${BigInt(5n)}`,
    [1, 2, 3].map(BigInt).join(),
    `${attempt(() => BigInt(1.5))} ${attempt(() => BigInt("1.5"))} ${attempt(() => 1n / (large - large))}`,
    `${attempt(() => 2n ** -1n)} ${attempt(() => BigInt.asIntN(-1, 1n))}`,
    `${BigInt.asIntN(8, 255n)} ${BigInt.asUintN(8, -1n)} ${BigInt.asIntN(64, large)} ${BigInt.asUintN(65, -large)}`,
    `${large.toString()} ${large.toString(36)} ${(-255n).toString(16)} ${large.valueOf() === large}`,
    `${Number(large)} ${Number(9_007_199_254_740_993n)} ${Number(-3n)} ${Boolean(0n)} ${Boolean(large)}`,
    `${flag.toString()} ${flag.valueOf()} ${(!flag).toString()} ${typeof large} ${large ? "yes" : "no"}`,
  ];
  return lines.join("\n");
}
