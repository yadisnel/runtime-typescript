// @filename: main.ts
export function empty(): boolean {
  let total;
  total += 1;
  return total;
}
export function none(): boolean {
  let total = null;
  total += 1;
  return total;
}
export function text(): boolean {
  let total;
  total += "a";
  return total;
}
export function either(flag: boolean): boolean {
  let total;
  if (flag) {
    total = 1;
  }
  total += 1;
  return total;
}
export function mixed(flag: boolean): boolean {
  let total;
  total = flag ? 1 : "a";
  total += "b";
  return total;
}
export function minus(): boolean {
  let total;
  total = "a";
  total -= 1;
  return total;
}
export function turns(): boolean {
  let total;
  for (const n of [1, 2]) {
    total += n;
  }
  return total;
}
export function steps(): boolean {
  let total;
  total = 1;
  total++;
  return total;
}
