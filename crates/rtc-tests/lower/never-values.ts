// What a function that never returns gives, used where a value of another type goes.
function fail(message: string): never {
  throw new RangeError(message);
}

function positive(value: number): number {
  if (value > 0) {
    return value;
  }
  return fail(`${value} is not positive`);
}

function first(values: string[]): string {
  const found: string = values[0] ?? fail("empty");
  return found;
}

function pick(value: number): { size: number } {
  return value > 1 ? { size: value } : fail("small");
}

function told(action: () => string | number): string {
  try {
    return `${action()}`;
  } catch (error) {
    return error instanceof RangeError ? error.message : "other";
  }
}

export function run(): string {
  return [
    told(() => positive(2)),
    told(() => positive(-1)),
    told(() => first(["a"])),
    told(() => first([])),
    told(() => pick(2).size),
    told(() => pick(1).size),
    told(() => {
      const size: number = fail("bound");
      return size + 1;
    }),
  ].join(",");
}
