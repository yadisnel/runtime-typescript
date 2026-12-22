import { action } from "rt:http";

export const rename = action((_ctx, name: string) => name.trim());
