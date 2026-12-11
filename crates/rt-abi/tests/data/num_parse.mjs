// Writes the edge cases of 004 FR-010 with the reference engine's results, one per line:
// operation <tab> radix <tab> input as JSON <tab> bits of the result in hex.
// Run with the pinned Node.js: node tests/data/num_parse.mjs > tests/data/num_parse.tsv
const view = new DataView(new ArrayBuffer(8));
const bits = (x) => {
  view.setFloat64(0, x);
  return view.getBigUint64(0).toString(16).padStart(16, "0");
};
const inputs = [
  "", " ", "  42  ", "\n\t 1.5 \r\n", " 12 ", "﻿7", " 7 ", "0", "-0", "+0", "00", "000123",
  "0x1F", "0X1f", "0x", "-0x10", "+0x10", "0x10000000000000001", "0b101", "0B", "0o17", "0o8", "1e3", "1E+2", "1e-7",
  "1e", "1e+", ".5", "5.", ".", "+.5", "-.5", "..5", "1.2.3", "Infinity", "-Infinity", "+Infinity", "infinity",
  "INFINITY", "Infinityx", "1_000", "١٢٣", "12abc", "abc", "0.1e-2", "1e309", "-1e309", "4.9e-324", "2e-324",
  "2.4703282292062328e-324", "9007199254740993", "9007199254740995", "123456789012345678901234567890",
  "1.7976931348623157e308", "1.7976931348623159e308", "0.0000001", "+-1", "--1", "1-", "0x1g", "7f", "ff", "z",
  "Z9", "11111111111111111111111111111111111111111111111111111111111111111", "0.30000000000000004",
  "3.141592653589793238462643383279", "1e1000000", "1e-1000000", "-", "+", "0e5", "0x0", "12e3.5", " 0x10 ",
];
const lines = [];
for (const s of inputs) {
  const j = JSON.stringify(s);
  lines.push(`number\t\t${j}\t${bits(Number(s))}`);
  lines.push(`parseFloat\t\t${j}\t${bits(parseFloat(s))}`);
  lines.push(`parseInt\t0\t${j}\t${bits(parseInt(s))}`);
  for (const r of [1, 2, 8, 10, 16, 36, 37]) lines.push(`parseInt\t${r}\t${j}\t${bits(parseInt(s, r))}`);
}
process.stdout.write(lines.join("\n") + "\n");
