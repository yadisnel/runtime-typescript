import { action } from "rt:http";
export const a = action(async (_ctx, name: string) => name);
export const b = action(async (_ctx, name: string) => name, { csrf: true });
export const other = { csrf: false };
