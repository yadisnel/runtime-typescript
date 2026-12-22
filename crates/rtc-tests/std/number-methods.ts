export function run(): string {
  const lines: string[] = [];
  lines.push([0, 1.005, 2.5, -2.5, 123.456, 1e21, NaN, -0.0000001].map((x) => x.toFixed(2)).join(" "));
  lines.push(`${(2.5).toFixed()} ${(0.5).toFixed(0)} ${(1.45).toFixed(1)} ${(0.000001).toFixed(7)}`);
  lines.push([0, 12345, 0.00015, -1.5e-9, Infinity].map((x) => x.toExponential(2)).join(" "));
  lines.push([0, 12345, 0.00015, -1.5e-9, Infinity].map((x) => x.toExponential()).join(" "));
  lines.push([0, 12345, 0.00015, 1e21, NaN].map((x) => x.toPrecision(3)).join(" "));
  lines.push([0, 12345, 0.00015, 1e21, NaN].map((x) => x.toPrecision()).join(" "));
  lines.push([255, -255, 0.5, 1e21, NaN, 0.1].map((x) => x.toString(16)).join(" "));
  lines.push([255, -255, 0.5, 1e21, NaN, 0.1].map((x) => x.toString()).join(" "));
  lines.push(`${(35).toString(36)} ${(7).valueOf() + 1}`);
  return lines.join("\n");
}
