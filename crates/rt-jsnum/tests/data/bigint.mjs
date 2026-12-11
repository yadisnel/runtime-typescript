// Writes BigInt operations with the reference engine's results, one per line: operation <tab> a <tab> b <tab> result,
// with a, b and the result in decimal (a thrown error is its name). The operands come from a fixed sequence, so the
// file is the same on every run. Run with the pinned Node.js: node tests/data/bigint.mjs > tests/data/bigint.tsv
let state = 0x2545f4914f6cdd1dn;
const mask = (1n << 64n) - 1n;
const next = () => {
  state ^= (state << 13n) & mask;
  state ^= state >> 7n;
  state ^= (state << 17n) & mask;
  return state;
};
const big = () => {
  const limbs = Number(next() % 6n);
  let v = 0n;
  for (let i = 0; i <= limbs; i++) v = (v << 64n) | next();
  v >>= next() % 64n;
  return next() % 3n === 0n ? -v : v;
};
const small = (n) => BigInt(Number(next() % BigInt(2 * n + 1)) - n);
const lines = [];
const out = (op, a, b, f) => {
  let r;
  try {
    r = f();
  } catch (e) {
    r = e.name;
  }
  lines.push(`${op}\t${a}\t${b}\t${r}`);
};
const special = [0n, 1n, -1n, 2n ** 64n, -(2n ** 64n), 2n ** 53n + 1n, 2n ** 1024n, 2n ** 1023n * 3n];
const operands = [...special, ...Array.from({ length: 300 }, big)];
for (let i = 0; i < operands.length; i++) {
  const a = operands[i];
  const b = operands[(i * 7 + 3) % operands.length];
  out("add", a, b, () => a + b);
  out("sub", a, b, () => a - b);
  out("mul", a, b, () => a * b);
  out("div", a, b, () => a / b);
  out("rem", a, b, () => a % b);
  out("and", a, b, () => a & b);
  out("or", a, b, () => a | b);
  out("xor", a, b, () => a ^ b);
  out("not", a, "", () => ~a);
  out("cmp", a, b, () => (a < b ? -1 : a > b ? 1 : 0));
  const s = small(200);
  out("shl", a, s, () => a << s);
  out("shr", a, s, () => a >> s);
  const e = small(20) < 0n ? -small(20) : small(20);
  out("pow", a % 1000n, e, () => (a % 1000n) ** e);
  const bits = BigInt(Number(next() % 130n));
  out("asUintN", a, bits, () => BigInt.asUintN(Number(bits), a));
  out("asIntN", a, bits, () => BigInt.asIntN(Number(bits), a));
  const radix = BigInt(2 + Number(next() % 35n));
  out("toString", a, radix, () => a.toString(Number(radix)));
  out("toNumber", a, "", () => {
    const n = Number(a);
    return Number.isFinite(n) ? BigInt(n) : String(n);
  });
  out("parse", a, "", () => BigInt(`  ${a}  `));
}
for (const x of [0, -0, 1, -1, 2 ** 53, 2 ** 53 + 2, 1e21, -1e300, 2 ** 1023, Number.MAX_VALUE]) {
  out("fromNumber", x, "", () => BigInt(x));
}
for (const t of ["0x1f", "0b101", "0o17", "", "  ", "12x", "-0x10", "1e3"]) {
  out("parseText", JSON.stringify(t), "", () => BigInt(t));
}
process.stdout.write(lines.join("\n") + "\n");
