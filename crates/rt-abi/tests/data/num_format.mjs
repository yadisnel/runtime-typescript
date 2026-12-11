// Writes the edge cases of 004 FR-009 with the reference engine's results, one per line:
// operation <tab> argument <tab> bits of the double in hex <tab> result.
// Run with the pinned Node.js: node tests/data/num_format.mjs > tests/data/num_format.tsv
const view = new DataView(new ArrayBuffer(8));
const bits = (x) => {
  view.setFloat64(0, x);
  return view.getBigUint64(0).toString(16).padStart(16, "0");
};
const values = [
  0, -0, NaN, Infinity, -Infinity, Number.MAX_VALUE, -Number.MAX_VALUE, Number.MIN_VALUE, 2.2250738585072014e-308,
  2.225073858507201e-308, Number.EPSILON, Number.MAX_SAFE_INTEGER, 2 ** 53, 2 ** 53 + 2, 2 ** 64, 1e21, 1e21 - 65536,
  9.999999999999999e20, 1e-6, 1e-7, 1.5e-7, 123456789, 0.1, 0.2, 0.3, 0.1 + 0.2, 1 / 3, 2 / 3, 123.456, -123.456,
  0.5, 1.5, 2.5, -2.5, 1.005, 1.45, 1.55, 8.345, 0.000001234, 1.23e-20, 4.35, 9.995, 99.995, 0.045, 1e100, 1e-100,
  25, 100, 1000000, 255, -255, 3.14159, 2.718281828459045, 1.7976931348623157e308, 5e-324, 0.0001, 0.00001,
  1234.5678, 1e15, 1e16, 1e17, 123e-20, 0.9999999999999999, 4.9406564584124654e-324,
];
const lines = [];
const out = (op, arg, x, f) => {
  let r;
  try {
    r = f();
  } catch (e) {
    r = `${e.name}`;
  }
  lines.push(`${op}\t${arg}\t${bits(x)}\t${r}`);
};
for (const x of values) {
  out("toString", "", x, () => x.toString());
  for (const radix of [2, 3, 8, 16, 36]) out("toRadix", radix, x, () => x.toString(radix));
  for (const d of [0, 1, 2, 5, 10, 20, 100]) out("toFixed", d, x, () => x.toFixed(d));
  out("toExponential", "", x, () => x.toExponential());
  for (const d of [0, 1, 2, 5, 10, 20, 100]) out("toExponential", d, x, () => x.toExponential(d));
  for (const p of [1, 2, 5, 10, 21, 100]) out("toPrecision", p, x, () => x.toPrecision(p));
  out("toInt32", "", x, () => x | 0);
  out("toUint32", "", x, () => x >>> 0);
}
process.stdout.write(lines.join("\n") + "\n");
