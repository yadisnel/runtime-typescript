// @filename: shapes.ts
export interface Shape {
  size: number;
}
// @filename: main.ts
import "shapes";
import type { Shape } from "shapes";
import type { Shape as Local } from "./shapes" with { type: "json" };
export type { Shape as Again } from "./shapes" with { type: "json" };
export type * from "./shapes" with { type: "json" };
export type { Shape, Local };
