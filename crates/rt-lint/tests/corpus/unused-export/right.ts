import { one } from "./numbers";
import * as names from "./names";
import type { Three } from "./numbers";
import { all } from "./index";
export * from "./open";
export const sum: Three = one + names.a + all;
// src/numbers.ts
export const one = 1;
export type Three = number;
// src/names.ts
export const a = 1;
export const b = 2;
// src/index.ts
export * from "./deep";
// src/deep.ts
export const all = 1;
// src/open.ts
export const open = 1;
