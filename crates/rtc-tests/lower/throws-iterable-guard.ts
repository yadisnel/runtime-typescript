// @throws: rt_cast_fail: Iterable<number, any, any>
function isIterable(value: unknown): value is Iterable<number> {
  return typeof value === "object";
}

function sum(value: unknown): number {
  let total = 0;
  if (isIterable(value)) for (const n of value) total += n;
  return total;
}

export function run(): string {
  return `${sum(1)} ${sum(["a"])}`;
}
