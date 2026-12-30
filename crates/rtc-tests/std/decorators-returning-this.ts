// @environment
// Decorators of methods that return `this` or take it, in a class that is not generic.
const lines: string[] = [];
function say(...parts: unknown[]): void { lines.push(parts.map((part) => String(part)).join(" ")); }
function noted<This, Args extends unknown[], R>(value: (this: This, ...args: Args) => R, context: ClassMethodDecoratorContext<This, (this: This, ...args: Args) => R>): (this: This, ...args: Args) => R {
  return function (this: This, ...args: Args): R { say("call", context.name, args.length); return value.apply(this, args); };
}
function seen(_value: unknown, context: ClassMethodDecoratorContext): void { say("seen", context.name); }
class Counter {
  count = 0;
  @noted add(by: number): this { this.count += by; return this; }
  @seen twice(): this { this.count *= 2; return this; }
  @seen same(other: this): boolean { return this === other; }
}
class Named extends Counter { name = "named"; }
const named = new Named();
say(named.add(2).twice().add(1).name, named.count, named.same(named));
export function run(): string { return lines.join("\n"); }
