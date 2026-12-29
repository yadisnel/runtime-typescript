// The order of two values that may be of several types is the one of the values they hold.

type Mixed = bigint | boolean | number | string;

function orders<T extends Mixed>(left: T, right: T): string {
  return [left < right, left <= right, left > right, left >= right].map(Number).join("");
}

function numbers(left: bigint | number, right: bigint | number): string {
  return [left < right, left <= right, left > right, left >= right].map(Number).join("");
}

function texts(left: string | number, right: string | number): string {
  return [left < right, left <= right, left > right, left >= right].map(Number).join("");
}

function mixed(left: bigint | string, right: bigint | string): string {
  return [left < right, left <= right, left > right, left >= right].map(Number).join("");
}

function dates(left: Date | number, right: Date | number): string {
  return [left < right, left <= right, left > right, left >= right].map(Number).join("");
}

function smallest(values: readonly (bigint | number)[]): bigint | number | undefined {
  let found: bigint | number | undefined;
  for (const value of values) {
    if (found === undefined || value < found) {
      found = value;
    }
  }
  return found;
}

const LARGE = 9007199254740993n;

export function run(): string {
  return [
    `${numbers(LARGE, 9007199254740992)} ${numbers(9007199254740992, LARGE)} ${numbers(LARGE, LARGE - 1n)}`,
    `${numbers(1, 2)} ${numbers(1n, Number.NaN)} ${numbers(-1n, -Infinity)}`,
    `${texts("b", "a")} ${texts("10", "9")} ${texts("10", 9)} ${texts(10, "9")} ${texts("x", 9)} ${texts(1, 1)}`,
    `${mixed(LARGE, "9007199254740992")} ${mixed("0x10", 16n)} ${mixed("1.5", 1n)} ${mixed(1n, "")} ${mixed("2", "10")}`,
    `${dates(new Date(5), 6)} ${dates(7, new Date(6))} ${dates(new Date(1), new Date(1))}`,
    `${orders<Mixed>(LARGE, true)} ${orders<Mixed>(true, 0n)} ${orders<Mixed>("a", "b")} ${orders<Mixed>(false, "1")}`,
    `${smallest([3, 2n, 1.5, LARGE])} ${smallest([LARGE, LARGE - 1n, 9007199254740994])}`,
  ].join("\n");
}
