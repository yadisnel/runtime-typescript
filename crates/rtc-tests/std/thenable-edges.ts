// Objects with a `then` that give promises, that may have none, that are generic, and those of a program's own interface.
type Ok<T> = (value: T) => void;
type Bad = (reason: unknown) => void;

class Box<T> {
  constructor(private readonly value: T) {}

  then(ok: Ok<T>, _bad: Bad): void {
    ok(this.value);
  }
}

class Delayed {
  then(ok: (value: string | Promise<string>) => void, _bad: Bad): void {
    ok(Promise.resolve("delayed"));
  }
}

class Failing {
  then(ok: (value: string | Promise<string>) => void, _bad: Bad): void {
    ok(Promise.reject(new RangeError("inner")));
  }
}

class Nested {
  then(ok: (value: Box<string> | Delayed) => void, _bad: Bad): void {
    ok(new Delayed());
  }
}

class Like<T> implements PromiseLike<T> {
  constructor(private readonly value: T) {}

  then<U = T, E = never>(
    ok?: ((value: T) => U | PromiseLike<U>) | null,
    _bad?: ((reason: unknown) => E | PromiseLike<E>) | null,
  ): PromiseLike<U | E> {
    const value = this.value;
    return new Promise<U>((resolve) => {
      if (ok) {
        resolve(ok(value));
      }
    });
  }
}

class Getter {
  get then(): (ok: Ok<string>) => void {
    return (ok) => ok("getter");
  }
}

const accessor = {
  get then(): (ok: Ok<string>) => void {
    return (ok) => ok("accessor");
  },
};

interface Maybe {
  readonly name: string;
  readonly then?: (ok: Ok<string>) => void;
}

function maybe(name: string, has: boolean): Maybe {
  const then = (ok: Ok<string>): void => ok(`then of ${name}`);
  return has ? { name, then } : { name };
}

async function text(work: () => unknown): Promise<string> {
  try {
    const value = await work();
    if (typeof value === "object" && value !== null && "name" in value) {
      return `object ${String(value.name)}`;
    }
    return String(value);
  } catch (error) {
    return error instanceof Error ? `${error.name}: ${error.message}` : "other";
  }
}

async function any(value: unknown): Promise<unknown> {
  return value;
}

async function nothing(value: Box<string>): Promise<void> {
  await value;
}

async function pair(): Promise<[string, number]> {
  const [left, right] = await Promise.all([new Box("left"), new Box(2)]);
  return [left, right];
}

function outcome(one: PromiseSettledResult<string>): string {
  return one.status === "fulfilled" ? one.value : String(one.reason);
}

async function settled(): Promise<string> {
  const all = await Promise.allSettled([new Box("kept"), new Failing()]);
  return `${outcome(all[0])};${outcome(all[1])}`;
}

export async function run(): Promise<string> {
  const lines: string[] = [];
  lines.push(await new Box("box"), String((await new Box(3)) + 1));
  lines.push(await new Delayed(), await new Nested());
  lines.push(await text(() => new Failing()), await text(() => any(new Failing())));
  lines.push(await text(() => maybe("one", true)), await text(() => maybe("two", false)));
  lines.push(await text(() => any(new Box("any"))), await text(() => nothing(new Box("void"))));
  const [left, right] = await pair();
  lines.push(left, String(right), await settled());
  const chained = await Promise.resolve(1).then((n) => new Like(n + 1)).then((n) => n * 10);
  lines.push(String(chained));
  const caught = await Promise.reject(new Error("no")).catch(() => new Like("caught"));
  lines.push(caught);
  const made = await new Promise<string>((resolve) => resolve(new Like("made")));
  lines.push(made, await new Getter(), await accessor);
  return lines.join(" | ");
}
