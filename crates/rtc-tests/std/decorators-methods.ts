// @environment
// Decorators that wrap methods, with what they see of the call.
const lines: string[] = [];
function say(...parts: unknown[]): void { lines.push(parts.map((part) => String(part)).join(" ")); }
const calls: string[] = [];

function logged<This, Args extends unknown[], Return>(
  method: (this: This, ...args: Args) => Return,
  context: ClassMethodDecoratorContext<This, (this: This, ...args: Args) => Return>,
): (this: This, ...args: Args) => Return {
  return function (this: This, ...args: Args): Return {
    calls.push(`${String(context.name)}(${args.join(",")})`);
    return method.call(this, ...args);
  };
}

function tagged(label: string) {
  return function <T extends abstract new (...args: never[]) => unknown>(target: T, context: ClassDecoratorContext<T>): T {
    calls.push(`class ${String(context.name)} ${label}`);
    return target;
  };
}

function doubled<This>(_value: undefined, context: ClassFieldDecoratorContext<This, number>): (initial: number) => number {
  calls.push(`field ${String(context.name)}`);
  return (initial) => initial * 2;
}

function bounded<This>(
  target: ClassAccessorDecoratorTarget<This, number>,
  context: ClassAccessorDecoratorContext<This, number>,
): ClassAccessorDecoratorResult<This, number> {
  calls.push(`accessor ${String(context.name)}`);
  return {
    set(value: number): void {
      target.set.call(this, Math.min(value, 10));
    },
  };
}

@tagged("v1")
class Calculator {
  @doubled base = 21;
  @bounded accessor limit = 0;

  @logged
  add(a: number, b: number): number {
    return a + b + this.base;
  }
}

function main(): void {
  const c = new Calculator();
  c.limit = 50;
  say(c.add(1, 2), c.base, c.limit);
  say(calls.join(" | "));
}

main();
export function run(): string { return lines.join("\n"); }
