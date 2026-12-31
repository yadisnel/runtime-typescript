// `NaN` and `Infinity` are globals that hold a number, with the methods of any other. The radix of `parseInt` is an
// integer of 32 bits.
export function run(): string {
  return [
    `${NaN.toString()} ${Infinity.toString()} ${NaN.toString(2)} ${Infinity.toString(36)}`,
    `${NaN.toFixed(2)} ${Infinity.toFixed()} ${NaN.toExponential(Infinity)} ${Infinity.toPrecision(3)}`,
    `${NaN.valueOf()} ${Infinity.valueOf() - 1} ${(-Infinity).toString()} ${NaN.toLocaleString("en")}`,
    [2 ** 32 + 2, 2 ** 32, -(2 ** 32) + 2, -(2 ** 31) - 2, 2 ** 31, Infinity, NaN, 2.9, 1, 37]
      .map((radix) => `${parseInt("11", radix)} ${Number.parseInt("11", radix)}`).join(),
  ].join("\n");
}
