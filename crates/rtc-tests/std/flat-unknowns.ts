// `flat` and `flatMap` go into the lists that an `unknown` or an interface holds.
interface Sized {
  readonly length: number;
}

function same(a: readonly unknown[], b: readonly unknown[]): boolean {
  return a.length === b.length && a.every((value, at) => Object.is(value, b[at]));
}

export function run(): string {
  const held: unknown[] = [1, [2, [3, "a"]], "b", { length: 1 }];
  const sizes: Sized[] = [["ab", "c"], "ab", { length: 5 }];
  const whole = {};
  const bound = [1].flatMap(function () {
    return [this];
  }, whole);
  return [
    `${held.flat().length} ${held.flat(2).length} ${held.flat(0).length}`,
    [1, 2].flatMap((value) => [value as unknown, [value]]).length,
    JSON.stringify([1, 2].flatMap((value): unknown => [value, [value]])),
    [1, [null, [undefined]]].flat(1).length,
    `${same(bound, [whole])} ${sizes.flat().length}`,
  ].join("\n");
}
