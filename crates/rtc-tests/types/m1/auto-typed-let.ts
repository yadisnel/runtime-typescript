export function evolves(): number {
  let x;
  const a = x + 1;
  const read = () => x + 1;
  x = 2;
  const b: string = x;
  return a + read();
}
export function neverAssigned(): number {
  let y;
  const fromClosure = () => y + 1;
  if (y == 1) {
    return 0;
  }
  return fromClosure();
}
