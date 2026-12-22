function mix(a: number, b: number): string {
  return `${a + b} ${a - b} ${a * b} ${a / b} ${a % b} ${a ** 2} ${-a} ${+b}`;
}

function bits(a: number, b: number): string {
  return `${a & b} ${a | b} ${a ^ b} ${a << b} ${a >> b} ${a >>> b} ${~a}`;
}

function assigned(start: number): number {
  let x = start;
  x += 3;
  x -= 1;
  x *= 4;
  x /= 2;
  x %= 7;
  x **= 2;
  x <<= 3;
  x >>= 1;
  x >>>= 0;
  x |= 1;
  x &= 13;
  x ^= 6;
  const before = x++;
  const after = --x;
  return before * 100 + after;
}

export function run(): string {
  return mix(7, 2) + "|" + bits(-9, 2) + "|" + assigned(5) + "|" + (0.1 + 0.2) + "|" + 0 / 0 + "|" + +"12" + +true;
}
