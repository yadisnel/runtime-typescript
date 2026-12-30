// @environment
// Decorators for any signature: optional and rest parameters, promises and errors.
const lines: string[] = [];
function say(...parts: unknown[]): void { lines.push(parts.map((part) => String(part)).join(" ")); }
function bound<This extends object, Args extends unknown[], R>(value: (this: This, ...args: Args) => R, context: ClassMethodDecoratorContext<This, (this: This, ...args: Args) => R>): void {
  say(String(context.name), context.metadata === undefined);
  void value;
}
function timed<This, Args extends unknown[], R>(value: (this: This, ...args: Args) => R, context: ClassMethodDecoratorContext<This, (this: This, ...args: Args) => R>): (this: This, ...args: Args) => R {
  const name = String(context.name);
  return function (this: This, ...args: Args): R { say("start", name, args.length); try { return value.apply(this, args); } finally { say("end", name); } };
}
class Service {
  names: string[] = [];
  @timed greet(name: string, mark = "!"): string { this.names.push(name); return `hi ${name}${mark}`; }
  @timed many(first: string, ...rest: number[]): number { return rest.length + first.length; }
  @timed parts({ a, b }: { a: number; b: number }, [c]: [number]): number { return a + b + c; }
  @bound @timed async later(n: number): Promise<number> { await Promise.resolve(); return n + 1; }
  @timed *each(n: number): Generator<number> { for (let i = 0; i < n; i++) yield i; }
  @timed maybe(a?: number): string { return String(a); }
}
const s = new Service();
say(s.greet("ada"), s.greet("bob", "?"), s.many("x", 1, 2, 3), s.parts({ a: 1, b: 2 }, [3]), s.maybe(), s.maybe(4));
say([...s.each(3)].join(","), s.names.join());
export function run(): string { return lines.join("\n"); }
