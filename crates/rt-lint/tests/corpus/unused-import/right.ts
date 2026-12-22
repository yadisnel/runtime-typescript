import whole, { one as first, type Three } from "./numbers";
import * as all from "./all";
import type { Four } from "./types";
import "./setup";
export { two } from "./numbers";
export const sum: Four = first + all.four;
export const kind: Three = whole;
// src/numbers.ts
export const one = 1;
export const two = 2;
export type Three = number;
const whole = 3;
export default whole;
// src/all.ts
export const four = 4;
// src/types.ts
export type Four = number;
// src/setup.ts
export {};
