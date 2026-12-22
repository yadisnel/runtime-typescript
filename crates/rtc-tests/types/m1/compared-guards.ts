// A guard compared with `true` or `false`, or assigned, narrows as the guard alone.
declare const value: string | number | Error;
declare function isNumber(x: unknown): x is number;
if (isNumber(value) === true) value.toFixed();
if (isNumber(value) !== false) value.toFixed();
if (true === isNumber(value)) value.toFixed();
if (isNumber(value) === false) value.toFixed();
else value.toFixed();
if ((typeof value === "string") === true) value.length;
if (value instanceof Error === false) value.message;
else value.message;
const numeric = isNumber(value);
if (numeric === true) value.toFixed();
if (numeric === false) value.toFixed();
let held: boolean;
if ((held = isNumber(value))) value.toFixed();
if (!(held = value instanceof Error)) value.message;
declare const flags: { on: boolean };
if (flags.on === true) value.toFixed();
export { held };
class Named {
  [this.q] = 1;
}
export { Named };
