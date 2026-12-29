// What the project declares: a text, bytes, the names of a folder without those that are not declared, and a file that is
// not there.
import { readBytes, readDir, readText } from "rt:comptime";

const lines = comptime(() => readText("data.txt").trimEnd().split("\n"));
const bytes = comptime(() => readBytes("data.txt").length);
const names = comptime(() => readDir("names"));
const absent = comptime((): string => {
  try {
    return readText("absent.txt");
  } catch (error) {
    return error instanceof Error ? error.message : "";
  }
});

export function run(): string {
  return `${lines.join("|")} ${bytes} ${names.join()} ${absent}`;
}
