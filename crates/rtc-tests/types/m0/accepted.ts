function add(a: number, b: number): number {
  return a + b;
}
const xs: number[] = [1, 2, 3];
let total = 0;
for (const x of xs) {
  total = add(total, x);
}
const point: { x: number; y: number } = { x: 1, y: 2 };
const pair: [string, number] = ["a", 1];
const label = `${pair[0]}: ${point.x + total}`;
while (total > 10) {
  total -= 1;
}
export { label, total };
