// What a function captures: the variable and not its value, one for each turn of a loop, and `this`.

function counter(start = 0): { up: () => number; down: () => number; value: () => number } {
  let value = start;
  return { up: () => ++value, down: () => --value, value: () => value };
}

function perTurn(): string {
  const all: (() => number)[] = [];
  for (let i = 0; i < 3; i += 1) {
    all.push(() => i);
    i += 0;
  }
  let shared = 0;
  for (shared = 0; shared < 3; shared += 1) {
    all.push(() => shared);
  }
  for (const value of [7, 8]) {
    all.push(() => value);
  }
  return all.map((read) => read()).join();
}

function changedInTurn(): string {
  const all: (() => number)[] = [];
  for (let i = 0; i < 6; i += 1) {
    all.push(() => i);
    if (i % 2 === 0) {
      i += 1;
    }
  }
  return all.map((read) => read()).join();
}

const curry = (a: number) => (b: number) => (c: number) => a * 100 + b * 10 + c;

function compose<T>(...all: ((value: T) => T)[]): (value: T) => T {
  return (value) => all.reduceRight((inner, f) => f(inner), value);
}

function memoized(f: (n: number) => number): (n: number) => number {
  const known = new Map<number, number>();
  return (n) => {
    const found = known.get(n);
    if (found !== undefined) {
      return found;
    }
    const made = f(n);
    known.set(n, made);
    return made;
  };
}

class Button {
  clicks = 0;
  readonly click = (): number => {
    this.clicks += 1;
    return this.clicks;
  };
  later(): () => string {
    return () => `${this.clicks} clicks`;
  }
}

export function run(): string {
  const [one, other] = [counter(), counter(10)];
  one.up();
  one.up();
  other.down();
  const lines = [`${one.value()} ${other.value()}`, perTurn(), changedInTurn(), String(curry(1)(2)(3))];
  lines.push(compose<string>((x) => `${x}!`, (x) => x.toUpperCase(), (x) => x + x)("ab"));
  let calls = 0;
  const fib: (n: number) => number = memoized((n) => {
    calls += 1;
    return n < 2 ? n : fib(n - 1) + fib(n - 2);
  });
  lines.push(`${fib(60)} ${calls}`);
  const button = new Button();
  const { click } = button;
  const later = button.later();
  click();
  click();
  lines.push(later());
  const early = (): string => late;
  const late = "defined after";
  lines.push(early(), ((...all: number[]) => all.length)(...[1, 2], 3).toString());
  return lines.join("\n");
}

console.log(run());
