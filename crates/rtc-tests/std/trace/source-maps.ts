// The source maps with which a server reads the errors of its pages.
// @filename: rt:maps/mod.ts
export { SourceMaps } from "../trace/source_maps.ts";
// @filename: main.ts
import { SourceMaps } from "rt:maps";

const MAPS = JSON.stringify([
  {
    version: 3,
    file: "cart.1a.js",
    sources: ["src/cart.tsx", "src/price.ts"],
    names: [],
    mappings: "AAAA,UAIE,OC48D2D,m3BD78D7D;;ICHO,CDYuB",
  },
]);

export function run(): string {
  const maps = new SourceMaps(MAPS);
  const lines: string[] = [];
  for (
    const [line, column] of [
      [1, 1],
      [1, 10],
      [1, 11],
      [1, 17],
      [1, 18],
      [1, 5000],
      [2, 1],
      [3, 1],
      [3, 4],
      [3, 5],
      [3, 6],
      [9, 1],
    ] satisfies [number, number][]
  ) {
    const place = maps.placeOf("cart.1a.js", line, column);
    lines.push(place === null ? "none" : `${place.file}:${place.line}:${place.column}`);
  }
  const others = ["rt.2b.js", "constructor", ""].map((name) => maps.placeOf(name, 1, 1) === null);
  return [...lines, others.join(), String(new SourceMaps("[]").placeOf("cart.1a.js", 1, 1))].join("\n");
}
