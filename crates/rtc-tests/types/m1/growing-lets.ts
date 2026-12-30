// A `let` without a type whose type grows at each turn of a loop has none (known-differences.md).
export function wraps(count: number): void {
  let list;
  for (let i = 0; i < count; i++) {
    list = { list };
  }
}
export function pairs(count: number): void {
  let pair = null;
  while (count > 0) {
    pair = [pair];
    count -= 1;
  }
}
