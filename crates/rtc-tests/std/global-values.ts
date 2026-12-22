export function run(): string {
  const lines: string[] = [];
  lines.push(["", " 12 ", "0x1f", "1e3", "a", "-0"].map((x) => `${Number(x)}`).join(" "));
  lines.push(`${Number()} ${Number(true)} ${Number(null)} ${Number(undefined)} ${Number(2.5)}`);
  lines.push(`[${String()}] ${String(1.5)} ${String(false)} ${String(null)} ${String([1, 2])} ${String(7n)}`);
  lines.push(`${Boolean()} ${Boolean("")} ${Boolean("a")} ${Boolean(0)} ${Boolean(NaN)} ${Boolean([])} ${Boolean(null)}`);
  lines.push(`${Object.is(NaN, NaN)} ${Object.is(0, -0)} ${Object.is("a", "a")} ${Object.is(1, "1")} ${Object.is(null, undefined)}`);
  lines.push(["1", "2.5", "x"].map(Number).join(" ") + " " + [1, 2].map(String).join("+"));
  lines.push(["a", "", "b"].filter(Boolean).join(" ") + " " + [0, 1, 2].filter(Boolean).length);
  return lines.join("\n");
}
