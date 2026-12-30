// The functions of `rt:fs` over the text of a path read nothing, so they are there for a build.
import { path } from "rt:fs";
const folder = comptime(() => path.join("a", "..", "b", path.basename("/x/c.txt", ".txt")));
export function run(): string { return folder; }
