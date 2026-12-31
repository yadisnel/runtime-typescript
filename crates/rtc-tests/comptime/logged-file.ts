// @threw: write
import { configureLog } from "rt:log";
const told = comptime(() => { configureLog({ output: { file: "build.log" } }); return 1; });

export function run(): string {
  return `${told}`;
}
