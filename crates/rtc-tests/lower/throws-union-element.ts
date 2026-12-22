// @throws: rt_cast_fail: string
function write(items: number[] | string[], value: number | string): string {
  items[0] = value;
  return `${items[0]}`;
}

export function run(): string {
  return `${write([1], 2)} ${write(["a"], "b")} ${write(["a"], 3)}`;
}
