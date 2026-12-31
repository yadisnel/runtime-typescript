// An import of types runs nothing: the module runs when another one imports a value of it, and in the order of those.
// @filename: main.ts
import type { Never } from "./never.ts";
import type { Late } from "./late.ts";
import { early } from "./early.ts";
import { late } from "./late.ts";
import { said } from "./log.ts";

export type Main = Never | Late;

export function run(): string {
  const main: Main = { late };
  return [...said, early, main.late].join("\n");
}
// @filename: early.ts
import type { Late } from "./late.ts";
import type { Main } from "./main.ts";
import { say } from "./log.ts";

say("early runs");

export const early: string = "early";

export function text(value: Late | Main): string {
  return "late" in value ? value.late : "";
}
// @filename: late.ts
import { say } from "./log.ts";

say("late runs");

export interface Late {
  late: string;
}

export const late = "late";
// @filename: never.ts
import { say } from "./log.ts";

say("never runs");

throw new Error("an import of types ran the module");

export interface Never {
  never: string;
}
// @filename: log.ts
export const said: string[] = [];

export function say(text: string): void {
  said.push(text);
}
