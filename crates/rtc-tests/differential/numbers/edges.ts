// The operators on the values where integers, doubles and 32-bit words differ.

const values = [
  0, -0, 1, -1, 0.5, -0.5, 1.5, 2, -2, 31, 32, 33, 2147483647, -2147483648, 2147483648, 4294967295, 4294967296,
  9007199254740991, -9007199254740991, 9007199254740992, 1e21, 5e-324, 1.7976931348623157e308, Infinity, -Infinity, NaN,
];

function shown(value: number): string {
  return Object.is(value, -0) ? "-0" : String(value);
}

function binary(left: number, right: number): string {
  const all = [
    left + right,
    left - right,
    left * right,
    left / right,
    left % right,
    left & right,
    left | right,
    left ^ right,
    left << right,
    left >> right,
    left >>> right,
    Math.min(left, right),
    Math.max(left, right),
    Math.imul(left, right),
  ];
  return all.map(shown).join();
}

function unary(value: number): string {
  const all = [
    -value,
    ~value,
    Math.trunc(value),
    Math.floor(value),
    Math.ceil(value),
    Math.round(value),
    Math.sign(value),
    Math.abs(value),
    Math.fround(value),
    Math.clz32(value),
    value | 0,
    value >>> 0,
  ];
  return `${all.map(shown).join()} ${Number.isInteger(value)} ${Number.isSafeInteger(value)}`;
}

function compared(left: number, right: number): string {
  const all = [left < right, left <= right, left > right, left >= right, left === right, Object.is(left, right)];
  return all.map((is) => (is ? "1" : "0")).join("");
}

function counted(value: number): string {
  let up = value;
  let down = value;
  const before = up++;
  const after = --down;
  return [before, after, up, down].map(shown).join();
}

export function run(): string {
  const lines: string[] = [];
  for (const left of values) {
    lines.push(unary(left), counted(left));
    for (const right of values) {
      lines.push(`${binary(left, right)} ${compared(left, right)}`);
    }
  }
  return lines.join("\n");
}

console.log(run());
