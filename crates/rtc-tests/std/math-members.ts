export function run(): string {
  const lines: string[] = [];
  const show = (name: string, ...values: number[]): void => {
    lines.push(name + " " + values.map((value) => (value === 0 && 1 / value < 0 ? "-0" : `${value}`)).join(" "));
  };
  const samples = [0, -0, 0.3, -0.5, 0.49999999999999994, 1.5, -1.5, 2.5, -2.7, 4503599627370495.5, 1e300, NaN];
  show("floor", ...samples.map((x) => Math.floor(x)));
  show("ceil", ...samples.map((x) => Math.ceil(x)));
  show("trunc", ...samples.map((x) => Math.trunc(x)));
  show("round", ...samples.map((x) => Math.round(x)));
  show("abs", ...samples.map((x) => Math.abs(x)));
  show("sign", ...samples.map((x) => Math.sign(x)));
  show("sqrt", Math.sqrt(2), Math.sqrt(-1), Math.sqrt(-0), Math.sqrt(Infinity));
  show("max", Math.max(1, 2), Math.max(-0, 0), Math.max(0, -0), Math.max(1, NaN), Math.max(), Math.max(3, 9, 4));
  show("min", Math.min(1, 2), Math.min(-0, 0), Math.min(0, -0), Math.min(NaN, 1), Math.min(), Math.min(3, 9, 4));
  show("spread", Math.max(...samples.slice(0, 11)), Math.min(...samples.slice(0, 11)), Math.max(...samples));
  show("hypot", Math.hypot(3, 4), Math.hypot(), Math.hypot(-3), Math.hypot(1, 2, 2), Math.hypot(1e200, 1e200, 0));
  show("hypot", Math.hypot(NaN, 1, Infinity), Math.hypot(NaN, -Infinity), Math.hypot(NaN, 1, 2), Math.hypot(-0, 0));
  show("imul", Math.imul(3, 4), Math.imul(-5, 12), Math.imul(0xffffffff, 5), Math.imul(0xfffffffe, 0x7fffffff));
  show("clz32", Math.clz32(0), Math.clz32(1), Math.clz32(-1), Math.clz32(0.5), Math.clz32(4294967296));
  show("fround", Math.fround(5.5), Math.fround(5.05), Math.fround(1e40), Math.fround(1.401298464324817e-46));
  show("f16round", ...[1.337, 65519.99, 65520, 5.960464477539063e-8, 2.98023223876953125e-8, 0.1].map((x) => Math.f16round(x)));
  show("pow", Math.pow(2, 10), Math.pow(1, Infinity), Math.pow(0, 0), Math.pow(-8, 1 / 3), Math.pow(2, -1074));
  show("exp", Math.exp(0), Math.exp(1), Math.exp(710), Math.expm1(0), Math.expm1(1e-10));
  show("log", Math.log(1), Math.log(Math.E), Math.log10(1000), Math.log2(8), Math.log1p(1e-10), Math.log(-1));
  show("angles", Math.sin(0), Math.sin(1), Math.cos(1), Math.tan(1), Math.sin(1e22), Math.cos(Math.PI));
  show("inverse", Math.asin(1), Math.acos(0), Math.atan(1), Math.atan2(1, -1), Math.atan2(-0, -0), Math.acos(2));
  show("hyperbolic", Math.sinh(1), Math.cosh(1), Math.asinh(1), Math.acosh(2), Math.atanh(0.5));
  show("cbrt", Math.cbrt(27), Math.cbrt(-8), Math.cbrt(2));
  show("constants", Math.E, Math.LN10, Math.LN2, Math.LOG10E, Math.LOG2E, Math.PI, Math.SQRT1_2, Math.SQRT2);
  const first = Math.random();
  const others = [0, 0, 0, 0].map(() => Math.random());
  lines.push(`random ${others.every((x) => x >= 0 && x < 1)} ${others.every((x) => x !== first)}`);
  return lines.join("\n");
}
