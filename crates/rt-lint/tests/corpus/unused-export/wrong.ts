import { one } from "./numbers";
import { all } from "./index";
export const sum = one + all;
// src/numbers.ts
export const one = 1;
export const two = 2; // finds lint::unused-export
export type Three = number; // finds lint::unused-export
const four = 4;
export { four, four as five }; // finds lint::unused-export // finds lint::unused-export
export default function six(): number { // finds lint::unused-export
  return 6;
}
// src/index.ts
export * from "./deep";
export { seven } from "./deep"; // finds lint::unused-export
// src/deep.ts
export const all = 1;
export const seven = 7;
export const eight = 8; // finds lint::unused-export
// src/group.ts
export * as group from "./nine"; // finds lint::unused-export
// src/nine.ts
export const nine = 9;
