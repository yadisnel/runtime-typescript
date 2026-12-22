// milestone: M1
// The conversions of 004, the limits of the types, and results that every engine rounds the same.
console.log(Number(""), Number(" 12 "), Number("0x1f"), Number("1_0"), Number(null), Number(undefined), Number(true), Number(12n));
console.log((255).toString(16), (0.1 + 0.2).toString(), (1e21).toString(), (0.5).toString(2), (-7).toString(2));
console.log((1.005).toFixed(2), (25).toExponential(), (123.456).toPrecision(4), (1e-7).toString());
console.log(Math.max(), Math.min(), Math.max(1, NaN), Object.is(Math.max(-0, 0), 0), Math.hypot(3, 4), Math.fround(0.1));
console.log(Math.round(-0.5), Math.round(2.5), Math.trunc(-1.9), Math.sign(-3), Math.cbrt(27), Math.clz32(1), Math.imul(65537, 65537));
console.log(Math.f16round(1.1), Math.sqrt(2), Math.log2(8), Math.log10(1000));
console.log(BigInt(2) ** 64n, BigInt.asIntN(8, 255n), BigInt.asUintN(8, -1n), (255n).toString(16));
const random = Array.from({ length: 1000 }, () => Math.random());
console.log(random.every((r) => r >= 0 && r < 1), new Set(random).size > 990);
console.log(Boolean(""), Boolean("0"), Boolean(NaN), Boolean([]), Boolean(0n));
