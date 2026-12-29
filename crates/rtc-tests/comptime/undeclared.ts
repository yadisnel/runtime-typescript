// @threw: denied names/c.txt
// A `catch` does not hide a file that is not declared.
import { readText } from "rt:comptime";
export const text = comptime(() => { try { return readText("names/c.txt"); } catch { return ""; } });
