// The members of the arrays that take no other type argument, written in std/lang.
class Point {
  constructor(readonly x: number, readonly y: number) {}
}

function numbers(values: readonly number[]): string {
  let out = "";
  for (const value of values) {
    out += `${value},`;
  }
  return out;
}

function missing(values: number[] | undefined): string {
  let asked = 0;
  const found = values?.find((value) => {
    asked += 1;
    return value > 1;
  });
  const last = values?.filter((value) => value > 1).at(-1);
  return `${found ?? -1} ${last ?? -1} ${asked}`;
}

export function run(): string {
  const values = [5, 3, 9, 1, 7];
  let out = `${values.at(0) ?? -1} ${values.at(-1) ?? -1} ${values.at(5) ?? -1} ${values.at(1.9) ?? -1}`;
  out += ` ${values.at(-6) ?? -1} ${values.at(NaN) ?? -1}\n`;
  const limit = 4;
  out += `${numbers(values.filter((value) => value > limit))} ${numbers(values.filter((_, index) => index % 2 === 0))}\n`;
  out += `${values.every((value) => value > 0)} ${values.every((value, index) => value > index)}\n`;
  out += `${values.find((value) => value < 4) ?? -1} ${values.find((value) => value > 10) ?? -1}\n`;
  out += `${values.findIndex((value) => value === 9)} ${values.findIndex((value) => value === 10)}\n`;
  out += `${values.findLast((value) => value > 4) ?? -1} ${values.findLastIndex((value) => value > 7)}\n`;
  out += `${values.findLastIndex((value) => value > 70)}\n`;
  out += `${numbers([1, 2, 3, 4, 5].copyWithin(0, 3))} ${numbers([1, 2, 3, 4, 5].copyWithin(1, 0, 3))}\n`;
  out += `${numbers([1, 2, 3, 4, 5].copyWithin(-2, -4, -1))} ${numbers([1, 2, 3].copyWithin(5, 0))}\n`;
  out += `${numbers([1, 2, 3].fill(0))} ${numbers([1, 2, 3].fill(8, 1))} ${numbers([1, 2, 3].fill(9, -3, -1))}\n`;

  const points = [new Point(1, 2), new Point(3, 4), new Point(5, 6)];
  const far = points.filter((point) => point.x > 1);
  out += `${far.length} ${far.at(0)?.y ?? -1} ${points.find((point) => point.y === 6)?.x ?? -1}\n`;
  const shrinking = [1, 2, 3, 4];
  let seen = "";
  shrinking.every((value) => {
    seen += `${value};`;
    shrinking.length = 2;
    return true;
  });
  const growing = [1, 2];
  growing.every((value) => growing.push(value) > 0);
  out += `${seen} ${numbers(growing)}\n`;
  out += `${missing(undefined)} | ${missing([1, 2, 3])}`;
  return out;
}
