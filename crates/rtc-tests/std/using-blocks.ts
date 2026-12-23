const log: string[] = [];

class Held {
  constructor(
    readonly name: string,
    readonly fails: boolean = false,
  ) {
    log.push(`+${name}`);
  }

  [Symbol.dispose](): void {
    log.push(`-${this.name}`);
    if (this.fails) {
      throw new Error(`dispose ${this.name}`);
    }
  }
}

class Louder extends Held {
  override [Symbol.dispose](): void {
    super[Symbol.dispose]();
    log.push("!");
  }
}

function maybe(name: string | null): Held | null {
  return name === null ? null : new Held(name);
}

function result(early: boolean): string {
  using a = new Held("a");
  using b = new Louder("b"),
    c = maybe(null);
  if (early) {
    return `early ${a.name}${b.name}${c === null}`;
  }
  log.push("body");
  return "late";
}

function described(error: unknown): string {
  if (error instanceof SuppressedError) {
    return `${error.name}(${error.message}; ${described(error.error)}; ${described(error.suppressed)})`;
  }
  return error instanceof Error ? error.message : "other";
}

function failing(body: boolean): string {
  try {
    using first = new Held("first", true);
    using second = new Held("second", true);
    if (body) {
      throw new Error(`body ${first.name} ${second.name}`);
    }
  } catch (error) {
    return described(error);
  }
  return "none";
}

function loops(): number {
  let count = 0;
  outer: for (let i = 0; i < 3; i++) {
    using outside = new Held(`o${i}`);
    for (using each of [new Held(`x${i}`), null, new Held(`y${i}`)]) {
      if (each === null) {
        continue;
      }
      count += 1;
      if (i === 1) {
        continue outer;
      }
      if (i === 2) {
        break outer;
      }
      log.push(outside.name + each.name);
    }
  }
  return count;
}

function literal(): string {
  const plain: Disposable = {
    [Symbol.dispose]() {
      log.push("literal");
    },
  };
  {
    using kept = plain;
    using held: Disposable | undefined = new Held("interface");
    log.push(typeof kept, typeof held);
  }
  return "done";
}

using top = new Held("top");

function lines(name: string, value: string): string {
  const line = `${name}: ${value} [${log.join(" ")}]`;
  log.length = 0;
  return line;
}

export function run(): string {
  return [
    lines("top", top.name),
    lines("early", result(true)),
    lines("late", result(false)),
    lines("two", failing(false)),
    lines("three", failing(true)),
    lines("loops", String(loops())),
    lines("literal", literal()),
  ].join("\n");
}
