// A function expression sees its own name.
export function run(): string {
  const fact = function self(n: number): number {
    return n <= 1 ? 1 : n * self(n - 1);
  };
  const other = fact;
  let count = 0;
  const walk = function down(n: number): string {
    count += 1;
    const again = (): string => (n === 0 ? "end" : `${n},${down(n - 1)}`);
    return again();
  };
  return `${fact(5)} ${other(3)} ${walk(3)} ${count}`;
}
