import { action } from "rt:http";
import * as http from "rt:http";
const options = { csrf: false };
export const a = action(async (_ctx, name: string) => name, { csrf: false }); // finds lint::csrf-off
export const b = http.action(async (_ctx, name: string) => name, { csrf: false }); // finds lint::csrf-off
export const c = action(async (_ctx, name: string) => name, options); // finds lint::csrf-off
