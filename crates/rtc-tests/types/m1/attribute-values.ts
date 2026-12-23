// @filename: values.ts
export const value = 1;
// @filename: main.ts
// A value of an import attribute is a string written as one (TS2858), and a string in any case (TS2322).
import { value } from "./values" with { field: 0 };
import { value as text } from "./values" with { field: `a` };
import { value as good } from "./values" with { field: "a" };
export { value as again } from "./values" with { field: ["a"] };
export const all = [value, text, good];
