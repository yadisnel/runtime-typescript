import whole, { one, type Three } from "./numbers"; // finds lint::unused-import
// finds lint::unused-import
// finds lint::unused-import
import type { Four } from "./types"; // finds lint::unused-import
import { six } from "./more"; // finds lint::unused-import
export const first: Four = one;
export const second: Three = whole + six;
