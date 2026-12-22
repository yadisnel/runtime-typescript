function kinds<T>(value: T): string {
  const all = [Number.isFinite(value), Number.isInteger(value), Number.isNaN(value), Number.isSafeInteger(value)];
  return all.map((is) => (is ? "1" : "0")).join("");
}

export function run(): string {
  const lines: string[] = [];
  lines.push([5, 5.5, NaN, Infinity, -0, 2 ** 53, 2 ** 53 - 1, -1e300].map((x) => kinds(x)).join(" "));
  lines.push(`${kinds("5")} ${kinds(true)} ${kinds(undefined)}`);
  const mixed: (number | string)[] = [1, "1", 0.5];
  lines.push(mixed.map((x) => kinds(x)).join(" "));
  lines.push(["3.14abc", "  -.5e1x", "abc", "Infinityx", "-0", "1e1000"].map((s) => `${Number.parseFloat(s)}`).join(" "));
  lines.push(`${Number.parseInt("42px")} ${Number.parseInt("0x1F")} ${Number.parseInt("101", 2)} ${Number.parseInt("z", 36)}`);
  lines.push(`${Number.parseInt("")} ${Number.parseInt("12", 1)} ${Number.parseInt("-12.9")} ${Number.parseInt("9", 8)}`);
  lines.push(`${Number.EPSILON} ${Number.MAX_SAFE_INTEGER} ${Number.MIN_SAFE_INTEGER} ${Number.MAX_VALUE}`);
  lines.push(`${Number.MIN_VALUE} ${Number.NaN} ${Number.POSITIVE_INFINITY} ${Number.NEGATIVE_INFINITY}`);
  return lines.join("\n");
}
