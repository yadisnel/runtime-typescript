type Reader = ((text: string) => number) | ((text: string, other?: string) => string);

function lengthOf(text: string): number {
  return text.length;
}

function twice(text: string, other = text): string {
  return text + other;
}

function reader(at: number): Reader {
  return at > 0 ? lengthOf : twice;
}

class Yes<T> {
  readonly yes = true;
  constructor(readonly value: T) {}
  either<U>(arms: { yes: (value: T) => U; no: (error: never) => U }): U {
    return arms.yes(this.value);
  }
  or(_other: T): T {
    return this.value;
  }
}

class No<E> {
  readonly yes = false;
  constructor(readonly error: E) {}
  either<U>(arms: { yes: (value: never) => U; no: (error: E) => U }): U {
    return arms.no(this.error);
  }
  or<T>(other: T): T {
    return other;
  }
}

function answer(at: number): Yes<number> | No<string> {
  return at > 0 ? new Yes(at) : new No("none");
}

export function run(): string {
  const lines: string[] = [];
  for (const at of [1, 0]) {
    const read = reader(at);
    lines.push(`${read("abc")}`);
    const given = answer(at);
    const arms = { yes: (value: number) => value + 1, no: (error: string) => error.length };
    lines.push(`${given.either(arms)} ${given.or(7)}`);
    lines.push(given.either({ yes: (value) => `yes ${value}`, no: (error) => `no ${error}` }));
  }
  return lines.join("\n");
}
