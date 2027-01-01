class Failure extends Error {
  readonly level = 2;
}

function levelOf<E>(error: E): number {
  if (error instanceof Failure) {
    const found = [error].filter((one) => one.level > 1);
    return found.length + error.level;
  }
  return 0;
}

function causeOf<E>(error: E): Error {
  return error instanceof Error ? error : new Error("made");
}

class Some {
  readonly some = true;
  constructor(readonly value: number) {}
  get(): number {
    return this.value;
  }
}

class None {
  readonly some = false;
  get(): never {
    throw new Failure("none");
  }
}

function pick(at: number): Some | None {
  return at > 0 ? new Some(at) : new None();
}

function wrapped(cause?: Error): string {
  const error = new TypeError("outer", cause === undefined ? {} : { cause });
  return error.cause instanceof Error ? error.cause.message : "no cause";
}

export function run(): string {
  const levels = [levelOf("text"), levelOf(1), levelOf(new Failure("a")), levelOf(new Error("b"))];
  const causes = [causeOf("text"), causeOf(2n), causeOf(new Failure("own"))].map((error) => error.message);
  const lines = [levels.join(), causes.join(), wrapped(), wrapped(new Error("inner"))];
  for (const at of [3, 0]) {
    try {
      const value: number = pick(at).get();
      lines.push(`${value}`);
    } catch (error) {
      lines.push(error instanceof Failure ? `${error.message} ${error.level}` : "other");
    }
  }
  return lines.join("\n");
}
