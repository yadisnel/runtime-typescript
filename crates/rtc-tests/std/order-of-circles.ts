// In a circle of modules, the one that something reaches first runs last, and reads what the others left.
// @filename: main.ts
import { outside } from "./outside.ts";
import { one, seen } from "./one.ts";
import { two } from "./two.ts";
import { said } from "./log.ts";

export function run(): string {
  return [...said, outside, one, two, seen()].join("\n");
}
// @filename: outside.ts
import { three } from "./three.ts";
import { say } from "./log.ts";

say("outside");

export const outside = `outside of ${three}`;
// @filename: one.ts
import { say } from "./log.ts";
import { two } from "./two.ts";

say("one");

export const one = `one of ${two}`;

export function seen(): string {
  return `seen ${two}`;
}

export function early(): string {
  try {
    return one;
  } catch (error) {
    return error instanceof ReferenceError ? "too early" : "another error";
  }
}
// @filename: two.ts
import { later } from "./three.ts";
import { early } from "./one.ts";
import { say } from "./log.ts";

say(`two, ${early()}, ${later()}`);

export const two = "two";
// @filename: three.ts
import { early } from "./one.ts";
import { say } from "./log.ts";
import { sibling } from "./sibling.ts";

say(`three, ${early()}, ${sibling}`);

export const three = "three";

export function later(): string {
  try {
    return three;
  } catch (error) {
    return error instanceof ReferenceError ? "later" : "another error";
  }
}
// @filename: sibling.ts
import { say } from "./log.ts";

say("sibling");

export const sibling = "sibling";
// @filename: log.ts
export const said: string[] = [];

export function say(text: string): void {
  said.push(text);
}
