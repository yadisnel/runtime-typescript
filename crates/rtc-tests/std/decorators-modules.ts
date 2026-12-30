// @environment
// Decorators and their factories imported by name, by default, under another name and as `* as`.
// @filename: tools.ts
export const lines: string[] = [];
export function say(...parts: unknown[]): void { lines.push(parts.map((part) => String(part)).join(" ")); }
export const tagged = (label: string) => <T extends abstract new (...args: never[]) => unknown>(target: T, context: ClassDecoratorContext<T>): void => {
  say("class", label, context.name, typeof target);
};
export default function counted(from: number) {
  return function <This>(_value: undefined, context: ClassFieldDecoratorContext<This, number>): (first: number) => number {
    say("field", context.name);
    return (first) => first + from;
  };
}
export function seen(_value: unknown, context: DecoratorContext): void { say("seen", context.kind, context.name); }
// @filename: shapes.ts
import counted, * as tools from "./tools.ts";
import { tagged as named } from "./tools.ts";

@named("shape")
export class Shape {
  @counted(10) width = 1;
  @tools.seen area(): number { return this.width * 2; }
}

@tools.tagged("default")
export default class {
  @counted(1) @counted(2) depth = 0;
}
// @filename: main.ts
import { lines, say } from "./tools.ts";
import Deep, { Shape } from "./shapes.ts";

class Wide extends Shape { override area(): number { return super.area() + 1; } }
say(new Shape().area(), new Wide().area(), new Deep().depth, Deep.name);
export function run(): string { return lines.join("\n"); }
