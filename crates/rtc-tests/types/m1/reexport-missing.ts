// @filename: source.ts
export const present = 1;
// @filename: withDefault.ts
const value = 1;
export default value;
// @filename: kinds.ts
export enum Kind {
  First,
}
// @filename: main.ts
export { present } from "./source";
export { default } from "./source";
export { absent } from "./source";
export { other } from "./withDefault";
export { Kind } from "./kinds";
