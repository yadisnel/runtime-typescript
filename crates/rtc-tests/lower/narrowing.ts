function describe(value: string | number | boolean | null | undefined): string {
  if (typeof value === "string") {
    return "s" + value;
  }
  if (typeof value !== "number") {
    return typeof value + (value === null) + (value === undefined) + (value == null);
  }
  return "n" + (value + 1);
}

function same(a: string | number, b: string | number | null): string {
  return `${a === b}${a !== b}`;
}

function must(value: string | undefined): string {
  return value! + "!";
}

export function run(): string {
  let last: string | undefined;
  const before = last === undefined;
  last = "set";
  return (
    describe("x") + describe(1) + describe(false) + describe(null) + describe(undefined) +
    same("a", "a") + same(1, "1") + same(1, 1) + same("a", null) + must("m") + before + last
  );
}
