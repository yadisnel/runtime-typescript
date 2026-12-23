// A function with a rest parameter held where a type names the parameters, and one that names them where the type has a
// rest parameter: in a variable, as a method and as an argument.
const lines: string[] = [];

function say(...parts: (string | number)[]): void {
  lines.push(`${parts.length}:${parts.join("+")}`);
}

function both(a: string | number, b?: string | number): void {
  lines.push(`${a}&${b}`);
}

class Log {
  readonly name: string;

  constructor(name: string) {
    this.name = name;
  }

  all(...parts: (string | number)[]): void {
    lines.push(`${this.name}${parts.length}:${parts.join("+")}`);
  }

  two(a: string | number, b?: string | number): void {
    lines.push(`${this.name}${a}&${b}`);
  }
}

interface Named {
  all(a: string, n: number): void;
}

interface Open {
  two(...parts: (string | number)[]): void;
}

function withNamed(call: (a: string, n: number) => void): void {
  call("arg", 2);
}

function withOpen(call: (...parts: (string | number)[]) => void): void {
  call("open", 3);
  call("one");
}

export function run(): string {
  const named: (a: string, n: number) => void = say;
  named("a", 1);
  const open: (...parts: (string | number)[]) => void = both;
  open("b", 2);
  open("c");

  const log = new Log("log");
  const asNamed: Named = log;
  asNamed.all("d", 4);
  const asOpen: Open = log;
  asOpen.two("e", 5);
  asOpen.two("f");

  withNamed(say);
  withNamed((a, n) => log.all(a, n));
  withOpen(both);
  withOpen(say);

  const held: { call: (a: string, n: number) => void } = { call: say };
  held.call("g", 6);
  const none: () => void = say;
  none();
  return lines.join("\n");
}
