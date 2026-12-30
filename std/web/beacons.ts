// The paths of the router where the browsers say how the pages went. A program has them when its
// settings bring the module that answers each one.
import type { Ctx } from "./context.ts";

/** Gives the pattern of the route of a path of the program; an empty text when no route has it. */
export type PatternOf = (path: string) => string;

/** What answers a beacon, outside any middleware of the program. */
type Beacon = (ctx: Ctx, patternOf: PatternOf) => Promise<Response>;

/** What answers at each path. */
export const beacons = new Map<string, Beacon>();
