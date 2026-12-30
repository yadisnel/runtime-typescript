// @environment
// Decorated classes with nothing between the brace and their first member, or with no member.
const lines: string[] = [];

class Point {
  name(): string {
    return "point";
  }
}

function seen<T extends abstract new (...args: never[]) => unknown>(_value: T, context: ClassDecoratorContext<T>): void {
  context.addInitializer(() => {
    lines.push(`made ${String(context.name)}`);
  });
}

function twice(_value: undefined, _context: ClassFieldDecoratorContext): (value: number) => number {
  return (value) => value * 2;
}

@seen
class Empty {}

@seen
class Extended extends Point {}

@seen
class Beside {@twice a = 1; b = 2;}

export function run(): string {
  const beside = new Beside();
  lines.push(`${new Empty() instanceof Empty} ${new Extended().name()} ${beside.a} ${beside.b}`);
  return lines.join("\n");
}
