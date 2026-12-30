// `import.meta` has the place of each module in its project (003 FR-024, JD-102).
// @filename: main.ts
import { place } from "./parts/my place.ts";
import { style } from "rt:cli";

export function run(): string {
  const { length } = import.meta.url;
  const base = new URL("./data.json", import.meta.url);
  return `${import.meta.url} ${import.meta.filename} ${import.meta["dirname"]} ${length};${place()};${base.href}${typeof style}`;
}
// @filename: parts/my place.ts
export function place(): string {
  return [import.meta.url, import.meta.filename, import.meta.dirname].join(" ");
}
