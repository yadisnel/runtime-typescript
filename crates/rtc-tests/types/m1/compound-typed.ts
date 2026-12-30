// @filename: main.ts
export function empty(): boolean {
  let total: number | undefined = undefined;
  total += 1;
  return total;
}
export function text(): boolean {
  let total: string | undefined = undefined;
  total += "a";
  return total;
}
export function both(flag: boolean): boolean {
  let total: string | number | undefined = undefined;
  if (flag) {
    total = 1;
  }
  total += "a";
  return total;
}
export function one(): boolean {
  let total: string | number = 1;
  total += "a";
  return total;
}
