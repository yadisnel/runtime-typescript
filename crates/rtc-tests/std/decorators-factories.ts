// @environment
// Functions that give generic decorators, written in every way.
const lines: string[] = [];
function say(...parts: unknown[]): void { lines.push(parts.map((part) => String(part)).join(" ")); }
const tagged = (label: string) => <T extends abstract new (...args: never[]) => unknown>(target: T, context: ClassDecoratorContext<T>): void => {
  say("class", label, context.name, typeof target);
};
function limit<N extends number>(most: N): <This>(value: undefined, context: ClassFieldDecoratorContext<This, number>) => (first: number) => number {
  return (_value, context) => {
    say("field", context.name);
    return (first) => Math.min(first, most);
  };
}
function traced(prefix: string) {
  function decorate<This, Args extends unknown[], Return>(
    method: (this: This, ...args: Args) => Return,
    context: ClassMethodDecoratorContext<This, (this: This, ...args: Args) => Return>,
  ): (this: This, ...args: Args) => Return {
    return function (this: This, ...args: Args): Return {
      say(prefix, context.name, args.length);
      return method.call(this, ...args);
    };
  }
  return decorate;
}
function typed<A>(name: string): <This>(value: undefined, context: ClassFieldDecoratorContext<This, A>) => void {
  return <This>(_value: undefined, context: ClassFieldDecoratorContext<This, A>): void => { say("typed", name, context.name); };
}
@tagged("one") @tagged("two")
class Shape {
  @limit(10) width = 50;
  @typed<string>("text") name = "s";
  @traced("->") area(height: number): number { return this.width * height; }
  @traced("=>") static make(...sizes: number[]): Shape { const made = new Shape(); made.width = sizes[0] ?? 0; return made; }
}
say(new Shape().area(3), Shape.make(4, 5).area(2), new Shape().name);
export function run(): string { return lines.join("\n"); }
