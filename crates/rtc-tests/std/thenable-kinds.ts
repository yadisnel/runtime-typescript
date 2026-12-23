// What a `then` of the program can do, and where the object that has it can be.
type Ok<T> = (value: T) => void;
type Bad = (reason: unknown) => void;

const lines: string[] = [];

function show(name: string, value: string | number | boolean | undefined): void {
  lines.push(`${name}=${value}`);
}

class Twice {
  then(ok: Ok<string>, bad: Bad): void {
    ok("first");
    ok("second");
    bad(new Error("third"));
  }
}

class Throws {
  then(_ok: Ok<string>, _bad: Bad): void {
    throw new RangeError("thrown");
  }
}

class Late {
  then(ok: Ok<number>, _bad: Bad): void {
    ok(1);
    throw new RangeError("late");
  }
}

class Refuses {
  then(_ok: Ok<string>, bad: Bad): void {
    bad(new TypeError("refused"));
  }
}

class Outer {
  then(ok: (value: number | Twice) => void): void {
    ok(new Twice());
  }
}

class Quiet {
  constructor(readonly name: string) {}

  then(ok: () => void): void {
    lines.push(`quiet ${this.name}`);
    ok();
  }
}

class Louder extends Quiet {
  override then(ok: () => void): void {
    lines.push(`louder ${this.name}`);
    ok();
  }
}

const text = "literal";
const literal = {
  text,
  then(ok: Ok<string>): void {
    ok(text);
  },
};

const held: { then: (ok: Ok<number>) => void } = { then: (ok) => ok(11) };

async function reason(value: unknown): Promise<string> {
  try {
    await value;
    return "nothing";
  } catch (error) {
    return error instanceof Error ? `${error.name}: ${error.message}` : "other";
  }
}

async function given(): Promise<string> {
  return new Twice();
}

async function returned(flag: boolean): Promise<string> {
  try {
    return flag ? await new Twice() : await new Throws();
  } finally {
    lines.push("finally");
  }
}

function quiet(name: string): Quiet {
  return name.length > 3 ? new Louder(name) : new Quiet(name);
}

export async function run(): Promise<string> {
  show("twice", await new Twice());
  show("throws", await reason(new Throws()));
  show("late", await new Late());
  show("refuses", await reason(new Refuses()));
  show("nested", await new Outer());
  show("literal", await literal);
  show("held", await held);
  show("returned", await returned(true));
  show("returned", await reason(returned(false)));
  show("given", await given());
  await quiet("one");
  await quiet("three");
  const either: Late | number = lines.length > 2 ? new Late() : 3;
  show("either", await either);
  const unknown: unknown = new Twice();
  show("unknown", String(await unknown));
  const plain: unknown = "plain";
  show("plain", String(await plain));
  const promise: unknown = Promise.resolve(5);
  show("promise", String(await promise));
  return lines.join(" | ");
}
