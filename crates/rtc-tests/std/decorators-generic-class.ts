// @environment
// Decorators of a generic class, of overloads and of members that use no `this`.
const lines: string[] = [];
function say(...parts: unknown[]): void { lines.push(parts.map((part) => String(part)).join(" ")); }
function seen(_value: unknown, context: ClassMethodDecoratorContext): void { say("seen", context.name, context.static); }
class Box<T> {
  #items: T[] = [];
  @seen put(item: T): this { this.#items.push(item); return this; }
  @seen first(): T | undefined { return this.#items[0]; }
  @seen static of<U>(one: U): Box<U> { return new Box<U>().put(one); }
}
say(new Box<number>().put(3).first(), Box.of("a").put("b").first());
function noted<This, Args extends unknown[], R>(label: string) {
  return function (value: (this: This, ...args: Args) => R, _context: ClassMethodDecoratorContext<This, (this: This, ...args: Args) => R>): (this: This, ...args: Args) => R {
    return function (this: This, ...args: Args): R { say(label, args.length); return value.call(this, ...args); };
  };
}
class Bag<T extends { id: number }> {
  #all: T[] = [];
  @observed accessor last: T | undefined = undefined;
  @observed count = 0;
  add(one: T): void { this.#all.push(one); this.last = one; this.count++; }
  @noted("size") size(): number { return this.#all.length; }
}
function observed(_value: unknown, context: ClassFieldDecoratorContext | ClassAccessorDecoratorContext): void { say(context.kind, context.name); }
const bag = new Bag<{ id: number; label: string }>();
bag.add({ id: 1, label: "one" });
say(bag.size(), bag.last?.label, bag.count);
class Many {
  read(key: string): string;
  read(key: number): number;
  @seen read(key: string | number): string | number { return key; }
}
say(new Many().read("a"), new Many().read(2));
function changed(value: () => string, context: ClassMethodDecoratorContext): () => string { return () => `${value()} ${String(context.name)}`; }
class Free { @changed @changed text(): string { return "free"; } @changed static text(): string { return "a"; } }
say(new Free().text(), Free.text());
export function run(): string { return lines.join("\n"); }
