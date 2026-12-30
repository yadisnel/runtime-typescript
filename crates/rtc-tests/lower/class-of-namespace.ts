// A class read from the namespace of a module is the same value as its name.
// @filename: shapes.ts
export class Shape {
  static made = 0;
  constructor(readonly name: string = "shape") {}
}
export class Box<T> {
  constructor(readonly held: T) {}
}
export function wrap<T>(held: T): T[] {
  return [held];
}
export function make(): string {
  return "made";
}
// @filename: main-shape.ts
export default class Main {
  readonly place = "main";
}
// @filename: all.ts
export * from "./shapes";
export { Shape as Renamed } from "./shapes";
export { default as Main } from "./main-shape";
export * as shapes from "./shapes";
// @filename: main.ts
import * as m from "./shapes";
import * as all from "./all";
import * as mainShape from "./main-shape";
import { Shape, shapes } from "./all";

type Maker = new () => { name: string };

function built(kind: Maker): string {
  return new kind().name;
}

function same(kind: typeof Shape): boolean {
  return kind === m.Shape;
}

export function run(): string {
  const kind = m.Shape;
  const table = { kind: m.Shape, made: m.make };
  const held = table.kind;
  const list = [m.Shape, all.Renamed];
  const box = m.Box;
  const main = mainShape.default;
  const wrap: (held: number) => number[] = m.wrap;
  const found: boolean[] = [
    kind === m.Shape,
    kind === Shape,
    kind === all.Shape,
    kind === all.Renamed,
    kind === shapes.Shape,
    kind === all.shapes.Shape,
    kind === table.kind,
    list[0] === list[1],
    same(all.Shape),
    main === all.Main,
    box === all.Box,
  ];
  const made = [
    new kind("a").name,
    built(m.Shape),
    built(all.Renamed),
    new held("b").name,
    new main().place,
    table.made(),
    `${wrap(2).length}`,
    `${kind.made}`,
  ];
  return `${found.join(" ")}; ${made.join(" ")}`;
}
