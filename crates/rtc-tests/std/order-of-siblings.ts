// The modules that one imports run in the order of its text, also when another one has named them before.
// @filename: main.ts
import { left } from "./left.ts";
import { right } from "./right.ts";
import "./alone.ts";
import { said } from "./log.ts";

export function run(): string {
  return [...said, left, right].join("\n");
}
// @filename: left.ts
import { middle } from "./middle.ts";
import { say } from "./log.ts";

say("left");

export const left = `left of ${middle}`;
// @filename: right.ts
import { last } from "./last.ts";
import { say } from "./log.ts";

say("right");

export const right = `right of ${last}`;
// @filename: middle.ts
import { first } from "./first.ts";
export { last } from "./last.ts";
import { say } from "./log.ts";

say("middle");

export const middle = `middle of ${first}`;
// @filename: last.ts
import { say } from "./log.ts";

say("last");

export const last = "last";
// @filename: first.ts
import { say } from "./log.ts";

say("first");

export const first = "first";
// @filename: alone.ts
import { say } from "./log.ts";

say("alone");
// @filename: log.ts
export const said: string[] = [];

export function say(text: string): void {
  said.push(text);
}
