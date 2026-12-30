// @threw: write
// A write of `rt:fs` ends the build at its call, although nothing waits for it.
import { writeText } from "rt:fs";
export const written = comptime(() => { writeText("data.txt", "x").catch(() => {}); return 1; });
