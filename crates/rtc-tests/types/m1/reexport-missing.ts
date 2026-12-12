// @filename: source.ts
export const present = 1;
// @filename: withDefault.ts
const value = 1;
export default value;
// @filename: main.ts
export { present } from "./source";
export { default } from "./source";
export { absent } from "./source";
export { other } from "./withDefault";
