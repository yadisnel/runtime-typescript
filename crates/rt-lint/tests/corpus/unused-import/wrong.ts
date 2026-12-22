import whole, { one, two, type Three } from "./numbers"; // finds lint::unused-import
import { three } from "./more"; // finds lint::unused-import
import * as all from "./all"; // finds lint::unused-import
import type { Four, Five } from "./types"; // finds lint::unused-import
import other, { six } from "./more"; // finds lint::unused-import
export const first: Four = one;
export const second: Three = whole + six;
// src/numbers.ts
export const one = 1;
export const two = 2;
export type Three = number;
const whole = 3;
export default whole;
// src/more.ts
export const three = 3;
export const six = 6;
export default 7;
// src/all.ts
export const four = 4;
// src/types.ts
export type Four = number;
export type Five = number;
