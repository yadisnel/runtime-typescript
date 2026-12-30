// `path.parse` of a path whose name is `..`, where Node says the name is `.` with the extension `.` (JD-160).
import { path } from "rt:fs";

export function run(): string {
  const { dir, base, ext, name } = path.parse("/..");
  return JSON.stringify([dir, base, ext, name, path.extname("/..")]);
}
