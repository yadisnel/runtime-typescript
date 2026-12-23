export function run(): string {
  const xs = [3, 1, 2];
  const none: number[] = [];
  const random = Array.from({ length: 1000 }, () => Math.random());
  return [
    Math.tanh(1), Math.trunc(-4.7), Object.is(Math.trunc(-0.5), -0), Math.atan2(1, -1), Math.hypot(3, 4), Math.hypot(),
    Math.hypot(NaN, Infinity), Math.imul(0xffffffff, 5), Math.max(), Math.min(), Math.max(1, NaN), Math.max(...xs),
    Math.min(...xs, 0), Math.max(...none), Object.is(Math.max(-0, 0), 0), Object.is(Math.min(0, -0), -0),
    Math.pow(2, 10), Math.pow(1, Infinity), Math.pow(NaN, 0), random.every((x) => x >= 0 && x < 1),
    new Set(random).size > 990, Math.E, Math.LN10, Math.LN2, Math.LOG10E, Math.LOG2E, Math.PI, Math.SQRT1_2, Math.SQRT2,
    xs.reduce((a, b) => Math.max(a, b)), [1.5, 2.5].map(Math.trunc).join(), [4, 9].map(Math.sqrt).join(),
  ].join("|");
}
