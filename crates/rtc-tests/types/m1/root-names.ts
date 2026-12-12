// @filename: /lib/values.ts
export const count = 1;
// @filename: /lib/index.ts
export * from "./values";
// @filename: /main.ts
import { count } from "./lib/index";
const text: string = count;
export { text };
