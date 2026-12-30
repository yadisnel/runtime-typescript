// The helpers of iterators, which ask for no more than what they give, and close what they leave.

const steps: string[] = [];

function* counted(name: string, last: number): Generator<number> {
  try {
    for (let value = 1; value <= last; value += 1) {
      steps.push(`${name}${value}`);
      yield value;
    }
  } finally {
    steps.push(`${name} over`);
  }
}

function shown(name: string, work: () => unknown): string {
  steps.length = 0;
  let result: string;
  try {
    result = JSON.stringify(work());
  } catch (error) {
    result = String(error);
  }
  return `${name}: ${result} [${steps.join(" ")}]`;
}

export function run(): string {
  const lines = [
    shown("take", () => counted("a", 9).take(2).toArray()),
    shown("none", () => counted("a", 9).take(0).toArray()),
    shown("drop", () => counted("a", 4).drop(2).toArray()),
    shown("map", () => counted("a", 3).map((value, place) => value * 10 + place).toArray()),
    shown("filter", () => counted("a", 6).filter((value) => value % 2 === 0).take(2).toArray()),
    shown("flat", () => counted("a", 2).flatMap((value) => counted(`b${value}-`, value)).toArray()),
    shown("find", () => counted("a", 9).find((value) => value > 2)),
    shown("some", () => counted("a", 9).some((value) => value === 2)),
    shown("every", () => counted("a", 9).every((value) => value < 2)),
    shown("reduce", () => counted("a", 4).reduce((sum, value) => sum + value)),
    shown("start", () => counted("a", 3).reduce((text, value) => `${text}${value}`, "-")),
    shown("empty", () => counted("a", 0).reduce((sum, value) => sum + value)),
    shown("negative", () => counted("a", 3).take(-1).toArray()),
    shown("throws", () =>
      counted("a", 3).map((value) => {
        if (value === 2) {
          throw new RangeError("two");
        }
        return value;
      }).toArray()),
    shown("map keys", () => new Map([["x", 1], ["y", 2]]).keys().map((key) => key + key).toArray()),
    shown("set", () => new Set([3, 1, 2]).values().drop(1).toArray()),
    shown("from", () => Iterator.from([5, 6, 7]).filter((_, place) => place !== 1).toArray()),
    shown("each", () => {
      let sum = 0;
      counted("a", 3).forEach((value, place) => {
        sum += value * place;
      });
      return sum;
    }),
  ];
  return lines.join("\n");
}

console.log(run());
