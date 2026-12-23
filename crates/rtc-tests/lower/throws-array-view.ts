// @throws: rt_cast_fail: number
function add(items: (string | number)[], value: string | number): number {
  items.push(value);
  return items.length;
}

export function run(): string {
  const numbers = [1];
  return `${add(["a"], 1)} ${add(numbers, 2)} ${add(numbers, "b")}`;
}
