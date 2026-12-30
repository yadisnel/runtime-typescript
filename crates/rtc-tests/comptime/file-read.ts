// @threw: denied names/c.txt
// The reads of `rt:fs` are of the paths that the project declares.
import { readText } from "rt:fs";
export const read = comptime(() => { readText("data.txt").catch(() => {}); readText("names/c.txt").catch(() => {}); return 1; });
