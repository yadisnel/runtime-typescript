// @threw: varies the folder of the process
// The place of the project in the machine is in no result.
import { path } from "rt:fs";
export const place = comptime(() => path.resolve("data.txt"));
