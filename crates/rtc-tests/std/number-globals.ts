// `NaN` and `Infinity` are globals that hold a number, with the methods of any other.
export function run(): string {
  return [
    `${NaN.toString()} ${Infinity.toString()} ${NaN.toString(2)} ${Infinity.toString(36)}`,
    `${NaN.toFixed(2)} ${Infinity.toFixed()} ${NaN.toExponential(Infinity)} ${Infinity.toPrecision(3)}`,
    `${NaN.valueOf()} ${Infinity.valueOf() - 1} ${(-Infinity).toString()} ${NaN.toLocaleString("en")}`,
  ].join("\n");
}
